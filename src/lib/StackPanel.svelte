<script lang="ts">
  import { untrack } from "svelte";
  import { openLink, type Action } from "./api";
  import AvailableList from "./AvailableList.svelte";
  import type { CatalogModel } from "./catalog";
  import Icon from "./Icon.svelte";
  import type { Settings } from "./settings";
  import { instanceOf, parseStack, services, stackHost, type Service, type StackState } from "./stack";
  import { modalityNames, modalityOfModel } from "./studio";

  let {
    form = $bindable(),
    models,
    catalog,
    loading,
    listError,
    onreload,
    busy,
    onrun,
    onask,
    onupdate,
    read,
    destination,
    visible,
  }: {
    form: Settings["stack"];
    models: string[];
    catalog: CatalogModel[];
    loading: boolean;
    listError: string;
    onreload: () => void;
    busy: boolean;
    onrun: (action: Action, title: string) => void;
    onask: (message: string, confirm: string) => Promise<boolean>;
    onupdate: () => void;
    /** What `strix-serve status` prints. */
    read: () => Promise<string>;
    /** The SSH destination, or null on this machine. */
    destination: string | null;
    visible: boolean;
  } = $props();

  let live = $state<StackState | null>(null);
  let unread = $state("");
  const running = $derived(live ? services(live, stackHost(destination, live.lan)) : []);

  async function refresh() {
    try {
      live = parseStack(await read());
      unread = "";
    } catch (cause) {
      live = null;
      unread = String(cause);
    }
  }

  // Looked at again while shown, and as soon as a task ends.
  $effect(() => {
    if (!visible) return;
    busy;
    const every = destination === null ? 5000 : 20000;
    let timer: ReturnType<typeof setTimeout>;
    let closed = false;
    async function look() {
      await untrack(refresh);
      if (!closed) timer = setTimeout(look, every);
    }
    untrack(look);
    return () => {
      closed = true;
      clearTimeout(timer);
    };
  });

  const engineUp = $derived(live?.up.has("stack-gufo") ?? false);
  /** The installed models that are not being served. */
  const available = $derived(
    models
      .filter((id) => !live?.models.some((m) => m.active && instanceOf(m.name).model === id))
      .map((id) => {
        const modality = modalityOfModel(id, catalog);
        // Without the engine up, `up` starts it, and only with a chat model.
        const blocked = !live
          ? "No se sabe qué hay en marcha"
          : !modality
            ? "Modalidad desconocida: añádelo abajo"
            : !engineUp && modality !== "llm"
              ? "Levanta antes un modelo de chat"
              : "";
        return {
          id,
          detail: modality ? modalityNames[modality] : "",
          label: engineUp ? "Añadir" : "Levantar",
          blocked,
        };
      }),
  );

  function start(id: string) {
    const modality = modalityOfModel(id, catalog);
    if (!modality) return;
    if (engineUp) onrun({ type: "add", modality, model: id, context: "" }, `Añadiendo ${id}`);
    else onrun({ type: "up", model: id, context: "", halogen: false, force: form.force }, `Levantando ${id}`);
  }

  async function stop(service: Service) {
    if (!service.stop) return;
    const { action, label } = service.stop;
    const message =
      action.type === "down"
        ? "Se detendrá todo el stack, con sus modelos y componentes."
        : action.type === "switch"
          ? `${service.label} se apagará y no volverá a levantarse hasta que lo enciendas.`
          : `Se quitará ${service.id}; las demás instancias se reinician.`;
    if (await onask(message, label)) onrun(action, `${label}: ${service.label}`);
  }

  /** Whether a switch is on, when the status tells. */
  function isOn(setting: string): boolean | null {
    if (!live) return null;
    if (setting === "chat" || setting === "webui") return live.up.has("stack-webui");
    if (setting === "litellm") return live.up.has("stack-litellm");
    if (setting === "db") return live.up.has("stack-db");
    if (setting === "lan") return live.up.size > 0 ? live.lan : null;
    return null;
  }

  const modalities = ["llm", "asr", "tts", "embedding", "rerank", "image", "video", "decision", "audio-generation", "frame-postprocess", "object-generation"];
  const switches = [
    ["chat", "Chat (Open WebUI)"],
    ["litellm", "LiteLLM"],
    ["webui", "Componente webui"],
    ["db", "Base de datos"],
    ["lan", "Red local"],
    ["autostart", "Arrancar al iniciar sesión"],
  ] as const;

  function up(event: SubmitEvent) {
    event.preventDefault();
    const { model, context, halogen, force } = form;
    onrun({ type: "up", model, context, halogen, force }, `Levantando ${model || "halogen"}`);
  }

  async function turn(setting: (typeof switches)[number][0], label: string, on: boolean) {
    // Opening the ports to the network is worth a second look.
    if (setting === "lan" && on && !(await onask("Los modelos quedarán accesibles sin clave desde tu red local.", "Activar"))) return;
    onrun({ type: "switch", setting, on }, `${label}: ${on ? "encendiendo" : "apagando"}`);
  }

  const stackCommand = (command: "status" | "ps" | "metrics" | "profiles", title: string) =>
    onrun({ type: "stack", command }, title);
</script>

<form class="card" onsubmit={up}>
  <fieldset disabled={busy}>
    <div class="row">
      <label>
        Modelo
        <input placeholder={form.halogen ? "el último, o repo / .hgn" : "qwen4-35b-a3b-q4"} required={!form.halogen} spellcheck="false" list="stack-models" bind:value={form.model} />
      </label>
      <label>Contexto <input placeholder="el anterior" bind:value={form.context} /></label>
    </div>
    <datalist id="stack-models">
      {#each models as id}<option value={id}></option>{/each}
    </datalist>
    <div class="row">
      <label class="check"><input type="checkbox" bind:checked={form.halogen} /> Motor halogen</label>
      <label class="check"><input type="checkbox" bind:checked={form.force} /> Liberar la GPU si está ocupada</label>
    </div>
  </fieldset>
  <div class="actions">
    <button type="button" class="danger" onclick={() => onrun({ type: "down" }, "Deteniendo el stack")} disabled={busy}><Icon name="stop" /> Detener todo</button>
    <button type="submit" class="primary" disabled={busy}><Icon name="play" /> Levantar</button>
  </div>
</form>

<div class="card">
  <header class="card-head"><span class="badge-icon"><Icon name="activity" /></span><div><h3>En marcha</h3><p>Servicios del stack y sus direcciones.</p></div></header>
  {#if unread}
    <p class="error" role="alert">{unread}</p>
  {:else if !live}
    <p class="hint">Consultando strix-serve…</p>
  {:else}
    <ul class="switches">
      {#each running as service (service.id)}
        <li>
          <span><span class={["dot", service.up ? "ok" : "bad"]}></span> {service.label}</span>
          {#if service.url}
            <button type="button" class="ghost link" title="Abrir en el navegador" onclick={() => openLink(service.url)}>{service.url}</button>
          {:else}
            <span class="hint">{service.up ? "en marcha" : "parado"}</span>
          {/if}
          {#if service.stop}
            <button type="button" class="danger" onclick={() => stop(service)} disabled={busy}>{service.stop.label}</button>
          {/if}
        </li>
      {/each}
    </ul>
    {#if destination !== null && !live.lan}
      <p class="hint">Los puertos solo se abren en el otro equipo; activa «Red local» para enlazarlos desde aquí.</p>
    {/if}
  {/if}
</div>

<AvailableList items={available} {loading} error={listError} {busy} {onreload} onstart={start} />

<div class="card">
  <header class="card-head"><span class="badge-icon"><Icon name="cpu" /></span><div><h3>Estado</h3><p>Consultas, diagnóstico y logs.</p></div></header>
  <div class="buttons">
    <button type="button" onclick={() => stackCommand("status", "Estado del stack")} disabled={busy}>Estado</button>
    <button type="button" onclick={() => stackCommand("ps", "Modelos levantados")} disabled={busy}>Modelos levantados</button>
    <button type="button" onclick={() => stackCommand("metrics", "Métricas")} disabled={busy}>Métricas</button>
    <button type="button" onclick={() => onrun({ type: "diagnose" }, "Doctor")} disabled={busy}>Doctor</button>
    <button type="button" onclick={() => stackCommand("profiles", "Perfiles")} disabled={busy}>Perfiles</button>
    <button type="button" onclick={onupdate} disabled={busy}>Actualizar Gufo</button>
  </div>
  <div class="row end">
    <label>Servicio <input placeholder="gufo, litellm, webui…" spellcheck="false" bind:value={form.logs} /></label>
    <button type="button" onclick={() => onrun({ type: "stackLogs", name: form.logs }, `Logs de ${form.logs || "gufo"}`)} disabled={busy}>Seguir logs</button>
  </div>
</div>

<div class="card">
  <header class="card-head"><span class="badge-icon"><Icon name="box" /></span><div><h3>Instancias adicionales</h3><p>Otros modelos junto al principal.</p></div></header>
  <div class="row end">
    <label>
      Modalidad
      <select bind:value={form.modality}>
        {#each modalities as modality}<option value={modality}>{modality}</option>{/each}
      </select>
    </label>
    <label>Modelo <input spellcheck="false" list="stack-models" bind:value={form.addModel} /></label>
    <button type="button" onclick={() => onrun({ type: "add", modality: form.modality, model: form.addModel, context: "" }, `Añadiendo ${form.addModel}`)} disabled={busy || !form.addModel.trim()}>Añadir</button>
    <button type="button" class="danger" onclick={() => onrun({ type: "remove", modality: form.modality, model: form.addModel }, `Quitando ${form.addModel}`)} disabled={busy || !form.addModel.trim()}>Quitar</button>
  </div>
</div>

<div class="card">
  <header class="card-head"><span class="badge-icon"><Icon name="puzzle" /></span><div><h3>Componentes</h3><p>Enciende y apaga las piezas del stack.</p></div></header>
  <ul class="switches">
    {#each switches as [setting, label]}
      <li>
        <span>{#if isOn(setting) !== null}<span class={["dot", { ok: isOn(setting) }]}></span>{/if} {label}</span>
        <button type="button" onclick={() => turn(setting, label, true)} disabled={busy}>Encender</button>
        <button type="button" onclick={() => turn(setting, label, false)} disabled={busy}>Apagar</button>
      </li>
    {/each}
  </ul>
  <p class="hint">El punto verde marca lo que está encendido ahora.</p>
</div>
