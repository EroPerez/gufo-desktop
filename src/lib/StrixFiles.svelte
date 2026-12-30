<script lang="ts">
  import Icon from "./Icon.svelte";
  import { readConfig, writeConfig, type ConfigFile, type Target } from "./api";

  let {
    where,
    onask,
  }: {
    where: Target | null;
    onask: (message: string, confirm: string) => Promise<boolean>;
  } = $props();

  const files: Record<ConfigFile, { label: string; hint: string }> = {
    gufo: {
      label: "Configuración de Gufo",
      hint: "Una línea CLAVE=VALOR por variable; # comenta. Por ejemplo CACHE_RAM_BYTES o NO_DRAFT.",
    },
    halogen: {
      label: "Configuración de Halogen",
      hint: "Una línea CLAVE=VALOR por variable; # comenta. Por ejemplo HALOGEN_CTX.",
    },
    profiles: {
      label: "Perfiles",
      hint: "Una línea por perfil: nombre motor modelo contexto npu puerto, con - en lo que no lleve.",
    },
  };

  let file = $state<ConfigFile>("gufo");
  /** The file as it was read, and from which machine; null until opened. */
  let loaded = $state<{ file: ConfigFile; where: Target; from: string; text: string } | null>(null);
  let text = $state("");
  let busy = $state(false);
  let notice = $state("");
  let error = $state("");

  const dirty = $derived(loaded !== null && text !== loaded.text);
  /** The connection moved to another machine since the file was read. */
  const moved = $derived(loaded !== null && loaded.from !== JSON.stringify(where));

  const discard = async () => !dirty || (await onask("Hay cambios sin guardar. ¿Descartarlos?", "Descartar"));

  async function attempt(work: () => Promise<void>) {
    busy = true;
    notice = "";
    error = "";
    try {
      await work();
    } catch (cause) {
      error = String(cause);
    } finally {
      busy = false;
    }
  }

  async function open() {
    if (!where || !(await discard())) return;
    const target = where;
    const wanted = file;
    await attempt(async () => {
      const found = await readConfig(target, wanted);
      loaded = { file: wanted, where: target, from: JSON.stringify(target), text: found };
      text = found;
    });
  }

  async function choose(next: ConfigFile) {
    if (await discard()) {
      file = next;
      loaded = null;
      notice = "";
      error = "";
    }
  }

  async function save() {
    if (!loaded) return;
    const { file: name, where: target, text: read } = loaded;
    await attempt(async () => {
      // The check and the write happen in one step on the target.
      if (!(await writeConfig(target, name, text, read))) {
        if (!(await onask("El fichero cambió desde que lo abriste. ¿Sobrescribirlo?", "Sobrescribir"))) return;
        await writeConfig(target, name, text, null);
      }
      const written = await readConfig(target, name);
      loaded = { file: name, where: target, from: JSON.stringify(target), text: written };
      text = written;
      notice = "Guardado. Se aplica al volver a levantar el stack.";
    });
  }
</script>

<div class="card">
  <header class="card-head"><span class="badge-icon"><Icon name="file" /></span><div><h3>Ficheros de strix-serve</h3><p>Configuración de los motores y perfiles.</p></div></header>
  <fieldset disabled={busy || where === null}>
    <label>
      Fichero
      <select value={file} onchange={async (e) => { const select = e.currentTarget; await choose(select.value as ConfigFile); select.value = file; }}>
        {#each Object.entries(files) as [id, { label }]}<option value={id}>{label}</option>{/each}
      </select>
    </label>
    {#if loaded && !moved}
      <label>
        Contenido
        <textarea class="config-editor" rows="10" spellcheck="false" bind:value={text}></textarea>
      </label>
    {/if}
  </fieldset>
  <p class="hint">{files[file].hint}</p>
  {#if moved}<p class="hint">La conexión cambió: vuelve a abrir el fichero.</p>{/if}
  {#if error}<p class="error" role="alert">{error}</p>{/if}
  {#if notice}<p class="hint" role="status">{notice}</p>{/if}
  <div class="actions">
    <button type="button" onclick={open} disabled={busy || where === null}>{loaded && !moved ? "Recargar" : "Abrir"}</button>
    <button type="button" class="primary" onclick={save} disabled={busy || !dirty || moved}>Guardar</button>
  </div>
</div>
