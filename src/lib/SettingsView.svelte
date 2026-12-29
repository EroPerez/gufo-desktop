<script lang="ts">
  import Icon from "./Icon.svelte";
  import { list, type EngineKind, type Target } from "./api";
  import { backend, type Settings } from "./settings";
  import StrixFiles from "./StrixFiles.svelte";

  let {
    settings = $bindable(),
    busy,
    where,
    ondiagnose,
    onupdate,
    onruntime,
    onask,
  }: {
    settings: Settings;
    busy: boolean;
    where: Target | null;
    ondiagnose: (kind: EngineKind) => void;
    onupdate: (kind: EngineKind) => void;
    onruntime: (runtime: "podman" | "docker") => void;
    onask: (message: string, confirm: string) => Promise<boolean>;
  } = $props();

  let files = $state<HTMLElement>();
  export const showConfigFiles = () => files?.scrollIntoView({ block: "start" });

  const local = $derived(settings.connection.mode === "local");
  const contained = $derived(local && settings.engines.gufo.runtime !== "native");
  /** What was asked about each engine, until something that changes it. */
  let version = $state("");
  let engine = $state("");
  let wanted = $state<"podman" | "docker">("docker");

  async function showVersion() {
    if (!where) return;
    version = "Consultando…";
    try {
      version = (await list(where, backend(settings, "gufo"), "version")).trim();
    } catch (cause) {
      version = String(cause);
    }
  }

  async function showEngine() {
    if (!where) return;
    engine = "Consultando…";
    try {
      const output = (await list(where, backend(settings, "strix"), "runtime")).trim();
      // An older strix-serve answers with its help.
      engine = output === "podman" || output === "docker"
        ? `Usa ${output}`
        : "Este strix-serve solo admite Podman: actualízalo para usar Docker";
    } catch (cause) {
      engine = String(cause);
    }
  }
</script>

<div class="page">
  <h2>Ajustes</h2>
  <p class="lead">Se guardan al escribir. Las rutas son del equipo donde corre cada motor.</p>

  <div class="card">
    <header class="card-head"><span class="badge-icon"><Icon name="cpu" /></span><div><h3>gufo</h3><p>El motor directo: ejecutable, carpetas y mantenimiento.</p></div></header>
    <fieldset>
      {#if local}
        <label>
          Ejecutar con
          <select bind:value={settings.engines.gufo.runtime} onchange={() => (version = "")}>
            <option value="native">gufo instalado en este equipo</option>
            <option value="podman">Podman (imagen oficial)</option>
            <option value="docker">Docker (imagen oficial)</option>
          </select>
        </label>
      {/if}
      {#if contained}
        <label>Imagen <input placeholder="ghcr.io/gufo-org/toolboxes/gufo-runtime:latest" spellcheck="false" bind:value={settings.engines.gufo.image} /></label>
        <p class="hint">Solo en Linux. La primera vez, pulsa «Actualizar gufo» para descargar la imagen.</p>
      {:else}
        <label>Ejecutable <input spellcheck="false" bind:value={settings.engines.gufo.program} /></label>
      {/if}
      <label>Carpeta de modelos <input placeholder="la de gufo por defecto" spellcheck="false" bind:value={settings.engines.gufo.modelsDir} /></label>
      <label>Carpeta de extensiones <input placeholder="la de gufo por defecto" spellcheck="false" bind:value={settings.engines.gufo.extensionsDir} /></label>
      <p class="hint">Para modelos con licencia en Hugging Face, ejecuta <code>hf auth login</code> en ese equipo. La app no guarda tokens.</p>
    </fieldset>
    {#if version}<p class="hint">{version}</p>{/if}
    <div class="actions">
      <button type="button" onclick={showVersion} disabled={where === null}>Ver versión</button>
      <button type="button" onclick={() => ondiagnose("gufo")} disabled={busy}>Diagnóstico</button>
      <button type="button" onclick={() => onupdate("gufo")} disabled={busy}>Actualizar gufo</button>
    </div>
  </div>

  <div class="card">
    <header class="card-head"><span class="badge-icon"><Icon name="server" /></span><div><h3>strix-serve</h3><p>El stack en contenedores.</p></div></header>
    <fieldset>
      <label>Ejecutable <input spellcheck="false" bind:value={settings.engines.strix.program} /></label>
      <div class="row end">
        <label>
          Motor de contenedores
          <select bind:value={wanted}>
            <option value="podman">Podman</option>
            <option value="docker">Docker</option>
          </select>
        </label>
        <button type="button" onclick={() => { engine = ""; onruntime(wanted); }} disabled={busy}>Cambiar</button>
      </div>
      <p class="hint">Para cambiarlo, detén antes el stack.</p>
    </fieldset>
    {#if engine}<p class="hint">{engine}</p>{/if}
    <div class="actions">
      <button type="button" onclick={showEngine} disabled={where === null}>Ver motor</button>
      <button type="button" onclick={() => ondiagnose("strix")} disabled={busy}>Doctor</button>
      <button type="button" onclick={() => onupdate("strix")} disabled={busy}>Actualizar Gufo</button>
    </div>
  </div>

  <div bind:this={files}>
    <StrixFiles {where} {onask} />
  </div>

  <div class="card">
    <header class="card-head"><span class="badge-icon"><Icon name="chat" /></span><div><h3>Chat</h3><p>Instrucciones y parámetros de las respuestas.</p></div></header>
    <fieldset>
      <label>Instrucciones del sistema <textarea rows="3" bind:value={settings.chat.system}></textarea></label>
      <div class="row">
        <label>Temperatura <input type="number" min="0" max="2" step="0.1" placeholder="por defecto" bind:value={settings.chat.temperature} /></label>
        <label>Máximo de tokens <input type="number" min="1" placeholder="por defecto" bind:value={settings.chat.maxTokens} /></label>
      </div>
      <label>
        Esfuerzo de razonamiento
        <select bind:value={settings.chat.reasoningEffort}>
          <option value="">por defecto</option>
          <option value="none">sin razonamiento</option>
          <option value="low">bajo</option>
          <option value="medium">medio</option>
          <option value="high">alto</option>
        </select>
      </label>
    </fieldset>
  </div>

  <div class="card">
    <header class="card-head"><span class="badge-icon"><Icon name="sun" /></span><div><h3>Apariencia</h3><p>Tema de la interfaz.</p></div></header>
    <label>
      Tema
      <select bind:value={settings.theme}>
        <option value="system">El del sistema</option>
        <option value="light">Claro</option>
        <option value="dark">Oscuro</option>
      </select>
    </label>
  </div>
</div>
