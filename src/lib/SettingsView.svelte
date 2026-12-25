<script lang="ts">
  import type { Settings } from "./settings";

  let {
    settings = $bindable(),
    busy,
    ondiagnose,
  }: { settings: Settings; busy: boolean; ondiagnose: (kind: "gufo" | "strix") => void } = $props();
</script>

<div class="page">
  <h2>Ajustes</h2>
  <p class="lead">Se guardan al escribir. Las rutas son del equipo donde corre cada motor.</p>

  <div class="card">
    <h3>gufo</h3>
    <fieldset>
      <label>Ejecutable <input spellcheck="false" bind:value={settings.engines.gufo.program} /></label>
      <label>Carpeta de modelos <input placeholder="la de gufo por defecto" spellcheck="false" bind:value={settings.engines.gufo.modelsDir} /></label>
      <label>Carpeta de extensiones <input placeholder="la de gufo por defecto" spellcheck="false" bind:value={settings.engines.gufo.extensionsDir} /></label>
      <p class="hint">Para modelos con licencia en Hugging Face, ejecuta <code>hf auth login</code> en ese equipo. La app no guarda tokens.</p>
    </fieldset>
    <div class="actions"><button type="button" onclick={() => ondiagnose("gufo")} disabled={busy}>Diagnóstico</button></div>
  </div>

  <div class="card">
    <h3>strix-serve</h3>
    <fieldset>
      <label>Ejecutable <input spellcheck="false" bind:value={settings.engines.strix.program} /></label>
    </fieldset>
    <div class="actions"><button type="button" onclick={() => ondiagnose("strix")} disabled={busy}>Doctor</button></div>
  </div>

  <div class="card">
    <h3>Chat</h3>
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
    <h3>Apariencia</h3>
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
