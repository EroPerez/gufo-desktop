<script lang="ts">
  import type { Action, EngineKind } from "./api";
  import EngineSwitch from "./EngineSwitch.svelte";
  import Icon from "./Icon.svelte";
  import type { ServerLog } from "./log";
  import LogPane from "./LogPane.svelte";
  import type { Settings } from "./settings";
  import StackPanel from "./StackPanel.svelte";

  let {
    engine = $bindable(),
    form = $bindable(),
    stack = $bindable(),
    connection,
    models,
    log,
    visible,
    manageable,
    busy,
    jobBusy,
    error,
    onstart,
    onstop,
    onrun,
    onask,
  }: {
    engine: EngineKind;
    form: Settings["server"];
    stack: Settings["stack"];
    connection: Settings["connection"];
    models: string[];
    log: ServerLog;
    visible: boolean;
    manageable: boolean;
    busy: boolean;
    jobBusy: boolean;
    error: string;
    onstart: () => void;
    onstop: () => void;
    onrun: (action: Action, title: string) => void;
    onask: (message: string, confirm: string) => Promise<boolean>;
  } = $props();

  function submit(event: SubmitEvent) {
    event.preventDefault();
    onstart();
  }
</script>

<div class="page wide">
  <div class="title">
    <h2>Servidor</h2>
    <EngineSwitch bind:engine running={{ gufo: log.running }} />
  </div>
  <p class="lead">
    {#if connection.mode === "url"}
      Por URL no se puede gestionar el servidor: usa «En este equipo» o SSH.
    {:else if !manageable}
      Indica primero el equipo en Conexión.
    {:else}
      {engine === "gufo" ? "Ejecuta gufo serve" : "Controla el stack de strix-serve"}
      {#if connection.mode === "ssh"}en <strong>{connection.destination}</strong> por SSH.{:else}en este equipo.{/if}
      {engine === "gufo" ? "Se detiene al cerrar la app." : "Sigue en marcha al cerrar la app."}
    {/if}
  </p>

  {#if engine === "gufo"}
    <form class="card" onsubmit={submit}>
      <fieldset disabled={log.running || busy || !manageable}>
        <label>
          Modelo
          <input required placeholder="qwen4-35b-a3b-q4" spellcheck="false" list="installed-models" bind:value={form.model} />
        </label>
        <datalist id="installed-models">
          {#each models as id}<option value={id}></option>{/each}
        </datalist>
        <div class="row">
          <label>Nombre público <input placeholder="opcional" spellcheck="false" bind:value={form.servedName} /></label>
          <label>Puerto <input type="number" min="1" max="65535" required bind:value={form.port} /></label>
        </div>
        <details>
          <summary>Opciones avanzadas</summary>
          <div class="row">
            <label>Contexto <input placeholder="automático" bind:value={form.context} /></label>
            <label>Sesiones <input type="number" min="1" placeholder="automático" bind:value={form.sessions} /></label>
            <label>
              Nivel de log
              <select bind:value={form.logLevel}>
                <option value="">info</option>
                <option value="error">error</option>
                <option value="warn">warn</option>
                <option value="debug">debug</option>
              </select>
            </label>
          </div>
          <label><span>Más opciones de <code>serve llm</code></span> <input placeholder="--speculative off" spellcheck="false" bind:value={form.extraArgs} /></label>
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
    <LogPane {log} {visible} />
  {:else}
    <StackPanel bind:form={stack} {models} busy={jobBusy || !manageable} {onrun} {onask} />
  {/if}
</div>
