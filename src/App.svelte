<script lang="ts">
  import {
    actionLogs, cancelAction, cancelChat, connect, disconnect, getStatus, list, runAction, runningServers, serverLogs,
    startServer, stopServer, stopExternal, type Action, type EngineKind, type Model, type Profile, type Status, discoverServers
  } from "./lib/api";
  import { isInstalled, isUnreviewed, parseExtensions, parseModels, type CatalogModel, type Extension } from "./lib/catalog";
  import type { Turn } from "./lib/chat";
  import { newChatId, type Summary } from "./lib/chats";
  import ChatView from "./lib/ChatView.svelte";
  import Confirm from "./lib/Confirm.svelte";
  import ConnectionView from "./lib/ConnectionView.svelte";
  import ExtensionsView from "./lib/ExtensionsView.svelte";
  import Icon from "./lib/Icon.svelte";
  import { emptyListing, type Listing } from "./lib/listing";
  import { appendBatch, emptyLog } from "./lib/log";
  import LogPane from "./lib/LogPane.svelte";
  import mark from "./lib/mark.svg";
  import ModelsView from "./lib/ModelsView.svelte";
  import ServerView from "./lib/ServerView.svelte";
  import { backend, loadSettings, saveSettings, serveArguments, target } from "./lib/settings";
  import SettingsView from "./lib/SettingsView.svelte";
  import StudioView from "./lib/StudioView.svelte";
  import { groupTasks, modalityNames, modalityOfModel, type Found, type Group, type Modality } from "./lib/studio";
  import { parseStack } from "./lib/stack";
  import { getVersion } from "@tauri-apps/api/app";
  import { listen } from "@tauri-apps/api/event";
  import { onMount, tick, untrack } from "svelte";

  type View = Group | "chat" | "models" | "extensions" | "server" | "connection" | "settings";
  const kinds: EngineKind[] = ["gufo", "strix"];
  const names: Record<EngineKind, string> = { gufo: "gufo", strix: "strix-serve" };

  let view = $state<View>("chat");
  let settings = $state(loadSettings());
  let turns = $state<Turn[]>([]);
  let chatId = $state(newChatId());
  let chatView = $state<ReturnType<typeof ChatView>>();
  let saved = $state<Summary[]>([]);
  /** A narrow window starts with the sidebar as an icon rail; the button still opens it. */
  const narrow = window.matchMedia("(max-width: 760px)");
  let collapsed = $state(narrow.matches);
  onMount(() => {
    const follow = () => (collapsed = narrow.matches);
    narrow.addEventListener("change", follow);
    return () => narrow.removeEventListener("change", follow);
  });
  let searching = $state(false);
  let query = $state("");
  let searchBox = $state<HTMLInputElement>();
  const recents = $derived(saved.filter((c) => c.title.toLowerCase().includes(query.trim().toLowerCase())));
  let settingsView = $state<ReturnType<typeof SettingsView>>();
  let activeId = $state<number | null>(null);
  let status = $state<Status | null>(null);
  let connecting = $state(false);
  let connectionError = $state("");
  /** The output of each `gufo serve` the app started, by modality. */
  let logs = $state<Partial<Record<Modality, typeof emptyLog>>>({});
  /** Where and how each of them was started: the form may change afterwards. */
  let launched = $state<Partial<Record<Modality, { target: string; port: number; model: string }>>>({});
  /** The modalities whose server is running. */
  let serving = $state<string[]>([]);
  /** The task on screen of each media view. */
  let tasks = $state<Record<Group, string>>({ audio: "transcribe", image: "generate", video: "generate", tools: "embeddings" });
  const studios: [Group, string][] = [["audio", "Audio"], ["image", "Imagen"], ["video", "Video"], ["tools", "Otras"]];
  let recording = $state(false);
  let serverBusy = $state(false);
  let serverError = $state("");
  /** The task of each engine: what it is doing and what it prints. */
  let jobs = $state({
    gufo: { title: "", type: "", log: emptyLog, open: false },
    strix: { title: "", type: "", log: emptyLog, open: false },
  });
  /** Lists by engine and machine, so switching engines shows what is known. */
  let modelLists = $state<Record<string, Listing<CatalogModel>>>({});
  let extensionLists = $state<Record<string, Listing<Extension>>>({});
  let question = $state<{ message: string; confirm: string; answer: (yes: boolean) => void } | null>(null);
  let version = $state("");
  /** Changes on every connect and disconnect, to discard late status answers. */
  let generation = 0;

  const models: Model[] = $derived(status?.state === "ready" ? status.models : []);
  const label = $derived(
    status === null ? "Desconectado"
      : status.state === "ready" ? "Conectado"
      : status.state === "loading" ? status.message
      : "Sin conexión",
  );
  const where = $derived(target(settings));
  /** Changes when lists would come from somewhere else. */
  const source = $derived(JSON.stringify([where, backend(settings, settings.engine)]));
  const modelList = $derived(modelLists[source] ?? emptyListing<CatalogModel>());
  const extensionList = $derived(extensionLists[source] ?? emptyListing<Extension>());
  const installed = $derived(modelList.items.filter(isInstalled).map((m) => m.id));
  const job = $derived(jobs[settings.engine]);
  const log = $derived(logs[settings.modality] ?? emptyLog);

  function profile(): Profile {
    const { mode, port, destination, sshPort, remotePort, baseUrl } = settings.connection;
    if (mode === "local") return { mode, port };
    if (mode === "ssh") return { mode, destination, sshPort: sshPort || null, remotePort };
    return { mode, baseUrl };
  }

  async function onconnect() {
    const mine = ++generation;
    connecting = true;
    connectionError = "";
    try {
      const next = await connect(profile());
      if (mine === generation) status = next;
    } catch (cause) {
      connectionError = String(cause);
    } finally {
      connecting = false;
    }
  }

  async function ondisconnect() {
    leftOnPurpose = true;
    generation++;
    status = null;
    await disconnect();
  }

  async function onstart() {
    if (!where) return;
    serverBusy = true;
    serverError = "";
    const { connection, modality } = settings;
    const server = settings.servers[modality];
    const { program, modelsDir, extensionsDir, runtime, image } = backend(settings, "gufo");
    try {
      const config = { ...server, modality, program, modelsDir, extensionsDir, runtime, image, extraArgs: serveArguments(modality, server) };
      await startServer(where, config);
      launched[modality] = { target: JSON.stringify(where), port: server.port, model: server.model };
      logs[modality] = { ...(logs[modality] ?? emptyLog), running: true, exit: null };
      serving = [...new Set([...serving, modality])];
      // Point the chat, or the modality's view, at the server just started.
      if (modality !== "llm") settings.ports[modality] = server.port;
      else {
        if (connection.mode === "ssh") connection.remotePort = server.port;
        else connection.port = server.port;
        await onconnect();
      }
    } catch (cause) {
      serverError = String(cause);
    } finally {
      serverBusy = false;
    }
  }

  /** A model was chosen in the server form: switch to the modality it is for,
   * leaving the form it was typed into as it was. */
  function pickModel(model: string, previous: string) {
    const found = modalityOfModel(model, modelList.items);
    if (!found || found === settings.modality) return;
    settings.servers[settings.modality].model = previous;
    settings.servers[found].model = model;
    settings.modality = found;
  }

  async function onstop() {
    serverBusy = true;
    try {
      await stopServer(settings.modality);
    } finally {
      serverBusy = false;
    }
  }

  // The servers to list: the ones found, plus the app's own still loading.
  let stopping = $state<number | null>(null);
  let stopError = $state("");
  const running = $derived.by(() => {
    const here = JSON.stringify(where);
    // A server found here is the app's only if it was started here.
    const mine = (modality: string, port: number) => {
      const own = launched[modality as Modality];
      return serving.includes(modality) && own?.target === here && own.port === port;
    };
    const list = found.map((f) => ({ ...f, mine: mine(f.modality, f.port), starting: false }));
    for (const modality of serving as Modality[]) {
      const own = launched[modality];
      // One started on another machine is stopped from the form below.
      if ((own && own.target !== here) || list.some((s) => s.mine && s.modality === modality)) continue;
      // Without a record, after a reload of the page, the form is the best guess.
      const { port, model } = own ?? settings.servers[modality];
      list.push({ modality, port, model, mine: true, starting: true });
    }
    return list;
  });

  async function stopRunning(server: { modality: string; port: number; model: string; mine: boolean }) {
    if (!where) return;
    const what = `${server.model} (puerto ${server.port})`;
    if (!server.mine && !(await ask(`La app no arrancó ${what}. ¿Detenerlo igualmente?`, "Detener"))) return;
    stopping = server.port;
    stopError = "";
    try {
      if (server.mine) await stopServer(server.modality);
      else await stopExternal(where, server.port);
      // A look already under way may still list it.
      await looking;
      await refreshServers();
    } catch (cause) {
      stopError = String(cause);
    } finally {
      stopping = null;
    }
  }

  async function startModel(model: string, modality: Modality) {
    const server = settings.servers[modality];
    const taken = found.find((f) => f.port === server.port);
    settings.modality = modality;
    // A public name belongs to the model it was typed for.
    if (server.model !== model) server.servedName = "";
    server.model = model;
    serverError = taken ? `El puerto ${server.port} lo usa ${taken.model}: detenlo o cambia el puerto.` : "";
    if (!taken) await onstart();
  }

  function ask(message: string, confirm: string): Promise<boolean> {
    return new Promise((resolve) => {
      question = {
        message,
        confirm,
        answer: (yes) => {
          question = null;
          resolve(yes);
        },
      };
    });
  }

  async function run(kind: EngineKind, action: Action, title: string) {
    if (!where) return;
    try {
      await runAction(where, backend(settings, kind), action);
      jobs[kind] = { title, type: action.type, log: { ...emptyLog, running: true }, open: true };
    } catch (cause) {
      const lines = [String(cause)];
      // A task already running keeps its log.
      if (!jobs[kind].log.running) jobs[kind] = { title, type: action.type, log: { ...emptyLog, lines, exit: "No se pudo ejecutar" }, open: true };
      else jobs[kind].open = true;
    }
  }

  async function update(kind: EngineKind) {
    const how = kind === "strix"
      ? "Se descargará la última imagen, se recompilarán las extensiones y se reiniciarán las instancias."
      : backend(settings, kind).runtime === "native"
        ? "Se usará el gestor de paquetes con el que se instaló; puede pedir tu contraseña."
        : "Se descargará la imagen y se recompilarán las extensiones. Reinicia después los servidores en marcha.";
    if (!(await ask(`¿Actualizar Gufo? ${how}`, "Actualizar"))) return;
    const action: Action = kind === "strix" ? { type: "stack", command: "update" } : { type: "update" };
    manage(kind, action, "Actualizando Gufo");
  }

  async function installExtension(source: string) {
    const unreviewed = isUnreviewed(source);
    const message = unreviewed
      ? `Nadie ha revisado «${source}». Una extensión es código que se compila y ejecuta con tus permisos. ¿La instalas?`
      : `¿Instalar la extensión ${source}? Se compila en el equipo de gufo.`;
    if (await ask(message, "Instalar")) {
      run(settings.engine, { type: "extensionInstall", source, confirmed: unreviewed }, `Instalando ${source}`);
    }
  }

  async function load<T>(
    lists: Record<string, Listing<T>>,
    listing: "models" | "extensions",
    parse: (output: string) => T[],
  ) {
    const key = source;
    if (!where || lists[key]?.loading) return;
    lists[key] = { items: lists[key]?.items ?? [], loading: true, error: "" };
    try {
      const output = await list(where, backend(settings, settings.engine), listing);
      lists[key] = { items: parse(output), loading: false, error: "" };
    } catch (cause) {
      lists[key] = { items: [], loading: false, error: String(cause) };
    }
  }

  const loadModels = () => load(modelLists, "models", parseModels);
  const loadExtensions = () => load(extensionLists, "extensions", parseExtensions);

  // Load a list the first time it is shown. Typing in a path must not.
  $effect(() => {
    view;
    settings.engine;
    untrack(() => {
      // The server view lists the installed models, to start them.
      if ((view === "models" || (view === "server" && where)) && !modelLists[source]) loadModels();
      if (view === "extensions" && !extensionLists[source]) loadExtensions();
    });
  });

  /** A task ended: what was listed may no longer be true. */
  function finished(type: string, ok: boolean) {
    modelLists = {};
    extensionLists = {};
    if (view === "models" || (view === "server" && where)) loadModels();
    if (view === "extensions") loadExtensions();
    if (type === "up" && ok && status?.state !== "ready") onconnect();
  }

  /** Disconnecting by hand must not be undone by the detection. */
  let leftOnPurpose = false;

  // The servers running, however they were started.
  let found = $state<Found[]>([]);
  let looking: Promise<Found[]> | null = null;
  function refreshServers(): Promise<Found[]> {
    looking ??= (async () => {
      const typed = Object.values(settings.ports).filter((p): p is number => !!p && p > 0 && p < 65536);
      try {
        return (found = await discoverServers(profile(), typed));
      } catch {
        return (found = []);
      } finally {
        looking = null;
      }
    })();
    return looking;
  }

  $effect(() => {
    const mode = settings.connection.mode;
    // Another machine is only asked once connected to it.
    if (mode !== "local" && status === null) {
      found = [];
      return;
    }
    let timer: ReturnType<typeof setTimeout>;
    let closed = false;
    async function look() {
      const now = await untrack(refreshServers);
      // A chat server already running on this machine needs no click.
      const { connection } = settings;
      const chat = now.some((f) => f.modality === "llm" && f.port === connection.port);
      if (!closed && mode === "local" && chat && !leftOnPurpose && !connecting && untrack(() => status) === null) onconnect();
      if (!closed) timer = setTimeout(look, mode === "local" ? 4000 : 20000);
    }
    untrack(look);
    return () => {
      closed = true;
      clearTimeout(timer);
    };
  });

  // Models and extensions are asked to whoever is serving: with the strix-serve
  // stack up, gufo may not even be installed here. Looked at once; the switch
  // is the user's afterwards.
  let followed = false;
  $effect(() => {
    if (followed || !where || (settings.connection.mode === "ssh" && status === null)) return;
    followed = true;
    untrack(async () => {
      const before = settings.engine;
      try {
        const output = await list(where!, backend(settings, "strix"), "status");
        if (settings.engine === before && serving.length === 0 && parseStack(output).up.has("stack-gufo")) settings.engine = "strix";
      } catch {
        // No strix-serve there.
      }
    });
  });

  $effect(() => saveSettings(settings));

  $effect(() => {
    document.documentElement.dataset.theme = settings.theme;
  });

  $effect(() => {
    if (status === null) return;
    const timer = setTimeout(
      async () => {
        const mine = generation;
        const next = await getStatus();
        if (mine === generation) status = next;
      },
      status.state === "ready" ? 5000 : 1000,
    );
    return () => clearTimeout(timer);
  });

  // Processes can outlive a reload of this page, so their logs are always polled.
  onMount(() => {
    let timer: ReturnType<typeof setTimeout>;
    let closed = false;
    async function poll() {
      try {
        serving = await runningServers();
        for (const modality of new Set([settings.modality, ...serving, ...Object.keys(logs)] as Modality[])) {
          const known = logs[modality] ?? emptyLog;
          const batch = await serverLogs(modality, known.next);
          if (batch.next || known.next) logs[modality] = appendBatch(known, batch);
        }
        for (const kind of kinds) {
          const current = jobs[kind];
          const batch = await actionLogs(kind, current.log.next);
          // Another task started while this one was being read.
          if (jobs[kind] !== current || !(batch.next || current.log.next)) continue;
          const wasRunning = current.log.running;
          current.log = appendBatch(current.log, batch);
          if (wasRunning && !batch.running) finished(current.type, batch.ok);
        }
      } finally {
        const active = serving.length > 0 || kinds.some((kind) => jobs[kind].log.running);
        if (!closed) timer = setTimeout(poll, active ? 500 : 2000);
      }
    }
    poll();
    return () => {
      closed = true;
      clearTimeout(timer);
    };
  });

  function newChat() {
    if (activeId !== null) return;
    turns = [];
    chatId = newChatId();
    view = "chat";
  }

  function show(next: View, engine?: EngineKind) {
    if (engine) settings.engine = engine;
    view = next;
  }

  /** Runs a command picked in a menu, showing why if it cannot. */
  function manage(kind: EngineKind, action: Action, title: string) {
    if (where) run(kind, action, title);
    else view = "connection";
  }

  const stackCommand = (command: "status" | "ps" | "metrics" | "profiles" | "update", title: string) => () =>
    manage("strix", { type: "stack", command }, title);

  async function searchChats() {
    collapsed = false;
    searching = true;
    // Retries a list that could not be read when the app started.
    chatView?.refresh();
    await tick();
    searchBox?.focus();
  }

  function closeSearch() {
    searching = false;
    query = "";
  }

  async function openChat(id: string) {
    view = "chat";
    await chatView?.open(id);
  }

  /** The items of the menu bar, by the id the backend sends. */
  const menu: Record<string, () => void> = {
    "chat.new": newChat,
    "chat.stop": () => activeId !== null && cancelChat(activeId),
    "chat.history": () => {
      show("chat");
      searchChats();
    },
    "chat.export": () => {
      show("chat");
      chatView?.exportChat();
    },
    "view.chat": () => show("chat"),
    "view.models": () => show("models"),
    "view.extensions": () => show("extensions"),
    "view.server": () => show("server"),
    "view.connection": () => show("connection"),
    "view.settings": () => show("settings"),
    ...Object.fromEntries(
      studios.flatMap(([group]) => [
        [`view.${group}`, () => show(group)],
        ...groupTasks(group).map((task) => [
          `${group}.${task.id}`,
          () => {
            tasks[group] = task.id;
            show(group);
          },
        ]),
      ]),
    ),
    "models.gufo": () => show("models", "gufo"),
    "models.strix": () => show("models", "strix"),
    "models.reload": () => {
      show("models");
      loadModels();
    },
    "models.update": () => manage(settings.engine, { type: "modelUpdate" }, "Actualizando modelos"),
    "extensions.install": async () => {
      show("extensions");
      await tick();
      document.getElementById("extension-source")?.focus();
    },
    "extensions.reload": () => {
      show("extensions");
      loadExtensions();
    },
    "extensions.update": () => manage(settings.engine, { type: "extensionUpdate" }, "Actualizando extensiones"),
    "server.start": () => {
      show("server", "gufo");
      if (!log.running && !serverBusy) onstart();
    },
    "server.stop": () => {
      show("server", "gufo");
      if (log.running) onstop();
    },
    "stack.panel": () => show("server", "strix"),
    "stack.config": async () => {
      show("settings");
      await tick();
      settingsView?.showConfigFiles();
    },
    "stack.down": () => manage("strix", { type: "down" }, "Deteniendo el stack"),
    "stack.status": stackCommand("status", "Estado del stack"),
    "stack.ps": stackCommand("ps", "Modelos levantados"),
    "stack.metrics": stackCommand("metrics", "Métricas"),
    "stack.profiles": stackCommand("profiles", "Perfiles"),
    "stack.update": () => update("strix"),
    "update.gufo": () => update("gufo"),
    "stack.logs": () =>
      manage("strix", { type: "stackLogs", name: settings.stack.logs }, `Logs de ${settings.stack.logs || "gufo"}`),
    "diagnose.gufo": () => manage("gufo", { type: "diagnose" }, "Diagnóstico"),
    "diagnose.strix": () => manage("strix", { type: "diagnose" }, "Doctor"),
    "connection.connect": () => {
      show("connection");
      onconnect();
    },
    "connection.disconnect": ondisconnect,
    "theme.system": () => (settings.theme = "system"),
    "theme.light": () => (settings.theme = "light"),
    "theme.dark": () => (settings.theme = "dark"),
  };

  onMount(() => {
    getVersion().then((found) => (version = found));
    const listening = listen<string>("menu", ({ payload }) => {
      // A question on screen is answered first.
      if (!question) menu[payload]?.();
    });
    return () => listening.then((unlisten) => unlisten());
  });

  const nav = [
    ["chat", "Chat", "chat"],
    ["models", "Modelos", "box"],
    ["audio", "Audio", "audio"],
    ["image", "Imagen", "image"],
    ["video", "Video", "video"],
    ["tools", "Otras", "tools"],
  ] as const;
  const engineNav = [
    ["server", "Servidor", "server"],
    ["extensions", "Extensiones", "puzzle"],
    ["connection", "Conexión", "plug"],
  ] as const;
</script>

{#snippet item(id: View, text: string, icon: Parameters<typeof Icon>[1]["name"])}
  <button class={["item", { active: view === id }]} aria-current={view === id ? "page" : undefined} title={text} onclick={() => (view = id)}>
    <Icon name={icon} /> <span class="text">{text}</span>
    {#if id === "server" && serving.length > 0}<span class="dot ok"></span>{/if}
    {#if id === "audio" && recording}<span class="dot bad" title="Micrófono abierto"></span>{/if}
  </button>
{/snippet}

<div class={["layout", { collapsed }]}>
  <nav>
    <div class="brand">
      <img src={mark} alt="" width="28" height="28" />
      <span class="text name">gufo</span>
      {#if version}<span class="badge text" title="Versión">v{version}</span>{/if}
      <button class="icon-button toggle" aria-label={collapsed ? "Mostrar barra lateral" : "Ocultar barra lateral"} aria-expanded={!collapsed} onclick={() => (collapsed = !collapsed)}><Icon name="sidebar" /></button>
    </div>

    <div class="scroller">
      <button class="item" title="Nuevo chat" onclick={newChat} disabled={activeId !== null}>
        <Icon name="compose" /> <span class="text">Nuevo chat</span>
      </button>
      {#each nav as [id, text, icon]}{@render item(id, text, icon)}{/each}

      <p class="section text">Motor</p>
      {#each engineNav as [id, text, icon]}{@render item(id, text, icon)}{/each}

      <div class="recents text">
        <div class="section">
          <span>Recientes</span>
          <button class="icon-button" aria-label="Buscar conversaciones" aria-expanded={searching} onclick={() => (searching ? closeSearch() : searchChats())}><Icon name="search" /></button>
        </div>
        {#if searching}
          <input bind:this={searchBox} type="search" placeholder="Buscar conversación" aria-label="Buscar conversación" bind:value={query} onkeydown={(e) => e.key === "Escape" && closeSearch()} />
        {/if}
        {#each recents as entry (entry.id)}
          <div class={["entry", { active: view === "chat" && entry.id === chatId }]}>
            <button class="title-button" disabled={activeId !== null && entry.id !== chatId} title={`${entry.title} · ${new Date(entry.updated).toLocaleString()}`} onclick={() => openChat(entry.id)}>{entry.title}</button>
            <button class="icon-button remove" aria-label="Borrar {entry.title}" disabled={activeId !== null && entry.id === chatId} onclick={() => chatView?.remove(entry)}><Icon name="close" /></button>
          </div>
        {:else}
          <p class="hint empty-recents">{query ? "Sin resultados." : "Tus conversaciones aparecerán aquí."}</p>
        {/each}
      </div>
    </div>

    <div class="bottom">
      {#each kinds as kind}
        {#if jobs[kind].log.running}
          <button class="task" title={jobs[kind].title} onclick={() => (jobs[kind].open = true)}><span class="spinner"></span> <span class="text">{jobs[kind].title}</span></button>
        {/if}
      {/each}
      <div class="account">
        <button class="status" title={`${label} · Conexión`} onclick={() => (view = "connection")}>
          <span class="avatar"><Icon name="cpu" /><span class={["dot", { ok: status?.state === "ready", wait: status?.state === "loading", bad: status?.state === "offline" }]}></span></span>
          <span class="text">
            <strong>{label}</strong>
            {#if status?.state === "loading"}<progress value={status.progress} max="1"></progress>
            {:else if status?.state === "offline"}<small>{status.message}</small>
            {:else if found.length > 0}<small title={found.map((f) => `${f.model} · ${f.port}`).join("\n")}>{found.length === 1 ? "1 servidor activo" : `${found.length} servidores activos`}</small>
            {:else}<small>Sin servidores activos</small>{/if}
          </span>
        </button>
        <button class={["icon-button", { active: view === "settings" }]} aria-label="Ajustes" title="Ajustes" onclick={() => (view = "settings")}><Icon name="gear" /></button>
      </div>
    </div>
  </nav>

  <main>
    <!-- All views stay mounted: a running answer keeps arriving behind them. -->
    <div class="view" hidden={view !== "chat"}>
      <ChatView bind:this={chatView} {models} settings={settings.chat} bind:turns bind:activeId bind:chatId bind:saved onask={ask} onnavigate={(to) => (view = to)} />
    </div>
    {#each studios as [group, title]}
      <div class="view" hidden={view !== group}>
        {#if group === "audio"}
          <StudioView {group} {title} bind:active={tasks[group]} bind:ports={settings.ports} {profile} {found} refresh={refreshServers} bind:recording />
        {:else}
          <StudioView {group} {title} bind:active={tasks[group]} bind:ports={settings.ports} {profile} {found} refresh={refreshServers} />
        {/if}
      </div>
    {/each}
    <div class="view" hidden={view !== "models"}>
      {#if where}
        <ModelsView
          bind:engine={settings.engine}
          listing={modelList}
          busy={job.log.running}
          onreload={loadModels}
          onrun={(action, title) => run(settings.engine, action, title)}
          onuse={(id) => {
            if (settings.engine === "gufo") {
              settings.modality = modalityOfModel(id, modelList.items) ?? settings.modality;
              settings.servers[settings.modality].model = id;
            }
            else settings.stack.model = id;
            view = "server";
          }}
          onextension={installExtension}
          onask={ask}
        />
      {:else}
        <p class="page hint">Para gestionar modelos conéctate en este equipo o por SSH.</p>
      {/if}
    </div>
    <div class="view" hidden={view !== "extensions"}>
      {#if where}
        <ExtensionsView
          bind:engine={settings.engine}
          listing={extensionList}
          busy={job.log.running}
          onreload={loadExtensions}
          onrun={(action, title) => run(settings.engine, action, title)}
          oninstall={installExtension}
          onask={ask}
        />
      {:else}
        <p class="page hint">Para gestionar extensiones conéctate en este equipo o por SSH.</p>
      {/if}
    </div>
    <div class="view" hidden={view !== "server"}>
      <ServerView
        bind:engine={settings.engine}
        bind:form={settings.servers[settings.modality]}
        bind:modality={settings.modality}
        running={serving}
        bind:stack={settings.stack}
        connection={settings.connection}
        models={installed}
        listing={modelList}
        onreload={loadModels}
        servers={{ list: running, stopping, error: stopError, onstop: stopRunning, onstartmodel: startModel }}
        onmodel={pickModel}
        {log}
        visible={view === "server"}
        readStack={() => list(where!, backend(settings, "strix"), "status")}
        manageable={where !== null}
        busy={serverBusy}
        jobBusy={jobs.strix.log.running}
        error={serverError}
        {onstart}
        {onstop}
        onrun={(action, title) => run("strix", action, title)}
        onask={ask}
          onupdate={() => update("strix")}
      />
    </div>
    <div class="view" hidden={view !== "connection"}>
      <ConnectionView bind:form={settings.connection} {status} busy={connecting} error={connectionError} {onconnect} {ondisconnect} />
    </div>
    <div class="view" hidden={view !== "settings"}>
      <SettingsView
        bind:this={settingsView}
        bind:settings
        {where}
        onask={ask}
        onupdate={update}
        onruntime={(runtime) => manage("strix", { type: "runtime", runtime }, `strix-serve con ${runtime}`)}
        busy={where === null || jobs.gufo.log.running || jobs.strix.log.running}
        ondiagnose={(kind) => run(kind, { type: "diagnose" }, kind === "gufo" ? "Diagnóstico" : "Doctor")}
      />
    </div>

    {#if kinds.some((kind) => jobs[kind].open)}
      <div class="activity">
        {#each kinds as kind}
          {#if jobs[kind].open}
            <section aria-label="Tarea de {names[kind]}">
              <h3>{names[kind]} · {jobs[kind].title}</h3>
              <LogPane log={jobs[kind].log} visible empty="Esperando salida…">
                {#snippet controls()}
                  {#if jobs[kind].log.running}
                    <button type="button" class="ghost" onclick={() => cancelAction(kind)}>Cancelar</button>
                  {/if}
                  <button type="button" class="ghost" aria-label="Ocultar" onclick={() => (jobs[kind].open = false)}><Icon name="close" /></button>
                {/snippet}
              </LogPane>
            </section>
          {/if}
        {/each}
      </div>
    {/if}
  </main>
</div>

{#if question}
  <Confirm message={question.message} confirm={question.confirm} onanswer={question.answer} />
{/if}
