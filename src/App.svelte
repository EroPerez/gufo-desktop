<script lang="ts">
  import {
    connect, disconnect, getStatus, serverLogs, startServer, stopServer,
    type Model, type Profile, type Status,
  } from "./lib/api";
  import type { Turn } from "./lib/chat";
  import ChatView from "./lib/ChatView.svelte";
  import ConnectionView from "./lib/ConnectionView.svelte";
  import Icon from "./lib/Icon.svelte";
  import { appendBatch, emptyLog } from "./lib/log";
  import mark from "./lib/mark.svg";
  import ServerView from "./lib/ServerView.svelte";
  import { loadSettings, saveSettings } from "./lib/settings";

  type View = "chat" | "server" | "connection";

  let view = $state<View>("chat");
  let settings = $state(loadSettings());
  let turns = $state<Turn[]>([]);
  let activeId = $state<number | null>(null);
  let status = $state<Status | null>(null);
  let connecting = $state(false);
  let connectionError = $state("");
  let log = $state(emptyLog);
  let serverBusy = $state(false);
  let serverError = $state("");
  /** Changes on every connect and disconnect, to discard late status answers. */
  let generation = 0;

  const models: Model[] = $derived(status?.state === "ready" ? status.models : []);
  const label = $derived(
    status === null ? "Desconectado"
      : status.state === "ready" ? "Conectado"
      : status.state === "loading" ? status.message
      : "Sin conexión",
  );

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
    generation++;
    status = null;
    await disconnect();
  }

  async function onstart() {
    serverBusy = true;
    serverError = "";
    const { connection, server } = settings;
    try {
      const target = connection.mode === "ssh"
        ? { mode: "ssh" as const, destination: connection.destination, sshPort: connection.sshPort || null }
        : { mode: "local" as const };
      await startServer(target, server);
      log = { ...log, running: true, exit: null };
      // Point the chat at the server just started.
      if (connection.mode === "ssh") connection.remotePort = server.port;
      else connection.port = server.port;
      await onconnect();
    } catch (cause) {
      serverError = String(cause);
    } finally {
      serverBusy = false;
    }
  }

  async function onstop() {
    serverBusy = true;
    try {
      await stopServer();
    } finally {
      serverBusy = false;
    }
  }

  $effect(() => saveSettings(settings));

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

  // The server can outlive a reload of this page, so the log is always polled.
  $effect(() => {
    let timer: ReturnType<typeof setTimeout>;
    let closed = false;
    async function poll() {
      try {
        log = appendBatch(log, await serverLogs(log.next));
      } finally {
        if (!closed) timer = setTimeout(poll, log.running ? 500 : 2000);
      }
    }
    poll();
    return () => {
      closed = true;
      clearTimeout(timer);
    };
  });

  const nav = [
    ["chat", "Chat", "chat"],
    ["server", "Servidor", "server"],
    ["connection", "Conexión", "plug"],
  ] as const;
</script>

<div class="layout">
  <nav>
    <div class="brand"><img src={mark} alt="" width="28" height="28" /> gufo <span class="badge">beta</span></div>
    <button class="item" onclick={() => { turns = []; view = "chat"; }} disabled={activeId !== null}>
      <Icon name="compose" /> Nuevo chat
    </button>
    {#each nav as [id, text, icon]}
      <button class={["item", { active: view === id }]} aria-current={view === id ? "page" : undefined} onclick={() => (view = id)}>
        <Icon name={icon} /> {text}
        {#if id === "server" && log.running}<span class="dot ok"></span>{/if}
      </button>
    {/each}

    <button class="status" onclick={() => (view = "connection")}>
      <span class={["dot", { ok: status?.state === "ready", wait: status?.state === "loading", bad: status?.state === "offline" }]}></span>
      <span>
        {label}
        {#if status?.state === "loading"}<progress value={status.progress} max="1"></progress>{/if}
        {#if status?.state === "offline"}<small>{status.message}</small>{/if}
      </span>
    </button>
  </nav>

  <main>
    <!-- All views stay mounted: a running answer keeps arriving behind them. -->
    <div class="view" hidden={view !== "chat"}>
      <ChatView {models} bind:turns bind:activeId />
    </div>
    <div class="view" hidden={view !== "server"}>
      <ServerView bind:form={settings.server} connection={settings.connection} {log} visible={view === "server"} busy={serverBusy} error={serverError} {onstart} {onstop} />
    </div>
    <div class="view" hidden={view !== "connection"}>
      <ConnectionView bind:form={settings.connection} {status} busy={connecting} error={connectionError} {onconnect} {ondisconnect} />
    </div>
  </main>
</div>
