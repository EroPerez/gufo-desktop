<script lang="ts">
  import { modalityNames, modalityOfExtension } from "./studio";
  import type { Action, EngineKind } from "./api";
  import { isUnreviewed, type Extension } from "./catalog";
  import EngineSwitch from "./EngineSwitch.svelte";
  import type { Listing } from "./listing";
  import Tile from "./Tile.svelte";

  let {
    engine = $bindable(),
    listing,
    busy,
    onreload,
    onrun,
    oninstall,
    onask,
  }: {
    engine: EngineKind;
    listing: Listing<Extension>;
    busy: boolean;
    onreload: () => void;
    onrun: (action: Action, title: string) => void;
    oninstall: (source: string) => void;
    onask: (message: string, confirm: string) => Promise<boolean>;
  } = $props();

  let source = $state("");
  let search = $state("");
  const shown = $derived(
    listing.items.filter((e) => `${e.name} ${e.description}`.toLowerCase().includes(search.toLowerCase())),
  );

  function submit(event: SubmitEvent) {
    event.preventDefault();
    if (source.trim()) oninstall(source.trim());
  }

  async function remove(name: string) {
    if (await onask(`¿Quitar la extensión ${name}?`, "Quitar")) onrun({ type: "extensionRemove", name }, `Quitando ${name}`);
  }
</script>

<div class="page wide">
  <div class="title">
    <h2>Extensiones</h2>
    <EngineSwitch bind:engine />
  </div>
  <p class="lead">Añaden modelos a gufo. Son código nativo: instala solo las de autores en quienes confíes.</p>

  <form class="filters" onsubmit={submit}>
    <input id="extension-source" placeholder="nombre, carpeta o URL@revisión" aria-label="Extensión a instalar" spellcheck="false" bind:value={source} />
    <button type="submit" class="primary" disabled={busy || !source.trim()}>Instalar</button>
  </form>
  {#if isUnreviewed(source.trim()) && source.trim()}
    <p class="hint">Nadie ha revisado esa fuente. La carpeta es una ruta del equipo donde corre gufo.</p>
  {/if}

  <div class="filters">
    <input type="search" placeholder="Buscar extensión" aria-label="Buscar extensión" bind:value={search} />
    <button type="button" onclick={() => onrun({ type: "extensionUpdate" }, "Actualizando extensiones")} disabled={busy || !listing.items.length}>Actualizar todas</button>
    <button type="button" onclick={onreload} disabled={listing.loading}>Recargar</button>
  </div>

  {#if listing.error}<p class="error" role="alert">{listing.error}</p>{/if}
  {#if listing.loading}<p class="hint">Cargando…</p>{/if}

  <ul class="cards">
    {#each shown as extension (extension.name)}
      {const modality = $derived(modalityOfExtension(extension.name))}
      <li class="card">
        <div class="head">
          <Tile name={extension.name} />
          <strong>{extension.name}</strong>
          <span class={["tag", { ok: extension.installed || extension.builtin, wait: extension.status === "needs update" }]}>
            {extension.status === "needs update"
              ? "Hay que recompilar"
              : extension.installed
                ? "Instalada"
                : extension.builtin
                  ? "Incluida"
                  : "Disponible"}
          </span>
        </div>
        <p>{extension.description}</p>
        <p class="hint">
          {[modality && modalityNames[modality], extension.version || extension.newest, extension.newest && extension.version && extension.newest !== extension.version ? `registro: ${extension.newest}` : "", extension.reason].filter(Boolean).join(" · ")}
        </p>
        <div class="actions">
          {#if extension.installed}
            <button type="button" class="ghost" onclick={() => remove(extension.name)} disabled={busy}>Quitar</button>
          {:else if !extension.builtin && extension.newest}
            <button type="button" class="primary" onclick={() => oninstall(extension.name)} disabled={busy}>Instalar</button>
          {/if}
        </div>
      </li>
    {/each}
  </ul>
</div>
