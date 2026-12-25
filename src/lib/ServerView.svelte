<script lang="ts">
  import Icon from "./Icon.svelte";
  import type { ServerLog } from "./log";
  import type { Settings } from "./settings";

  let {
    form = $bindable(),
    connection,
    log,
    visible,
    busy,
    error,
    onstart,
    onstop,
  }: {
    form: Settings["server"];
    connection: Settings["connection"];
    log: ServerLog;
    visible: boolean;
    busy: boolean;
    error: string;
    onstart: () => void;
    onstop: () => void;
  } = $props();

  let output = $state<HTMLElement>();
  let copied = $state(false);
  const manageable = $derived(connection.mode !== "url" && (connection.mode === "local" || !!connection.destination));

  /** Whether to keep the newest line in sight: until the user scrolls up. */
  let follow = true;

  function onscroll() {
    if (output) follow = output.scrollHeight - output.scrollTop - output.clientHeight < 40;
  }

  $effect(() => {
    log.next;
    if (visible && follow && output) output.scrollTop = output.scrollHeight;
  });

  function submit(event: SubmitEvent) {
    event.preventDefault();
    onstart();
  }

  async function copy() {
    await navigator.clipboard.writeText(log.lines.join("\n"));
    copied = true;
    setTimeout(() => (copied = false), 1500);
  }
</script>

<div class="page wide">
  <h2>Servidor</h2>
  <p class="lead">
    {#if connection.mode === "local"}
      Ejecuta <code>gufo serve</code> en este equipo.
    {:else if connection.mode === "ssh" && connection.destination}
      Ejecuta <code>gufo serve</code> en <strong>{connection.destination}</strong> por SSH.
    {:else if connection.mode === "ssh"}
      Indica primero el equipo en Conexión.
    {:else}
      Por URL no se puede arrancar el servidor: usa «En este equipo» o SSH.
    {/if}
    Se detiene al cerrar la app.
  </p>

  <form class="card" onsubmit={submit}>
    <fieldset disabled={log.running || busy || !manageable}>
      <label>Modelo <input required placeholder="qwen4-35b-a3b-q4" spellcheck="false" bind:value={form.model} /></label>
      <div class="row">
        <label>Nombre público <input placeholder="opcional" spellcheck="false" bind:value={form.servedName} /></label>
        <label>Puerto <input type="number" min="1" max="65535" required bind:value={form.port} /></label>
      </div>
      <details>
        <summary>Opciones avanzadas</summary>
        <label>Ejecutable de gufo <input required spellcheck="false" bind:value={form.program} /></label>
        <label><span>Más opciones de <code>serve llm</code></span> <input placeholder="--sessions 2" spellcheck="false" bind:value={form.extraArgs} /></label>
      </details>
    </fieldset>

    {#if error}<p class="error" role="alert">{error}</p>{/if}
    <div class="actions">
      {#if log.running}
        <button type="button" class="danger" onclick={onstop} disabled={busy}><Icon name="stop" /> {busy ? "Deteniendo…" : "Detener servidor"}</button>
      {:else}
        <button type="submit" class="primary" disabled={busy || !manageable}><Icon name="play" /> Arrancar servidor</button>
      {/if}
    </div>
  </form>

  <div class="card logs">
    <header>
      <span><span class={["dot", { ok: log.running }]}></span> {log.running ? "En marcha" : (log.exit ?? "Detenido")}</span>
      <button type="button" class="ghost" onclick={copy} disabled={!log.lines.length}>
        <Icon name="copy" /> {copied ? "Copiado" : "Copiar"}
      </button>
    </header>
    <pre bind:this={output} {onscroll} aria-label="Logs del servidor">{log.lines.join("\n") || "Aquí aparecerán los logs."}</pre>
  </div>
</div>
