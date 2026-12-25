<script lang="ts">
  import type { Action } from "./api";
  import Icon from "./Icon.svelte";
  import type { Settings } from "./settings";

  let {
    form = $bindable(),
    models,
    busy,
    onrun,
    onask,
  }: {
    form: Settings["stack"];
    models: string[];
    busy: boolean;
    onrun: (action: Action, title: string) => void;
    onask: (message: string, confirm: string) => Promise<boolean>;
  } = $props();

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

  const stackCommand = (command: "status" | "ps" | "metrics" | "profiles" | "update", title: string) =>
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
  <h3>Estado</h3>
  <div class="buttons">
    <button type="button" onclick={() => stackCommand("status", "Estado del stack")} disabled={busy}>Estado</button>
    <button type="button" onclick={() => stackCommand("ps", "Modelos levantados")} disabled={busy}>Modelos levantados</button>
    <button type="button" onclick={() => stackCommand("metrics", "Métricas")} disabled={busy}>Métricas</button>
    <button type="button" onclick={() => onrun({ type: "diagnose" }, "Doctor")} disabled={busy}>Doctor</button>
    <button type="button" onclick={() => stackCommand("profiles", "Perfiles")} disabled={busy}>Perfiles</button>
    <button type="button" onclick={() => stackCommand("update", "Actualizando Gufo")} disabled={busy}>Actualizar Gufo</button>
  </div>
  <div class="row end">
    <label>Servicio <input placeholder="gufo, litellm, webui…" spellcheck="false" bind:value={form.logs} /></label>
    <button type="button" onclick={() => onrun({ type: "stackLogs", name: form.logs }, `Logs de ${form.logs || "gufo"}`)} disabled={busy}>Seguir logs</button>
  </div>
</div>

<div class="card">
  <h3>Instancias adicionales</h3>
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
  <h3>Componentes</h3>
  <ul class="switches">
    {#each switches as [setting, label]}
      <li>
        <span>{label}</span>
        <button type="button" onclick={() => turn(setting, label, true)} disabled={busy}>Encender</button>
        <button type="button" onclick={() => turn(setting, label, false)} disabled={busy}>Apagar</button>
      </li>
    {/each}
  </ul>
  <p class="hint">«Estado» muestra cuáles están encendidos.</p>
</div>
