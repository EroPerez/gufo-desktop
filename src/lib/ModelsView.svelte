<script lang="ts">
  import type { Action, EngineKind } from "./api";
  import { isInstalled, size, type CatalogModel } from "./catalog";
  import EngineSwitch from "./EngineSwitch.svelte";
  import type { Listing } from "./listing";
  import { modalityNames, modalityOfModel } from "./studio";

  let {
    engine = $bindable(),
    listing,
    busy,
    onreload,
    onrun,
    onuse,
    onextension,
    onask,
  }: {
    engine: EngineKind;
    listing: Listing<CatalogModel>;
    busy: boolean;
    onreload: () => void;
    onrun: (action: Action, title: string) => void;
    onuse: (id: string) => void;
    onextension: (name: string) => void;
    onask: (message: string, confirm: string) => Promise<boolean>;
  } = $props();

  let search = $state("");
  let installedOnly = $state(false);

  const shown = $derived(
    listing.items.filter(
      (m) =>
        (!installedOnly || isInstalled(m)) &&
        `${m.id} ${m.description} ${m.extension}`.toLowerCase().includes(search.toLowerCase()),
    ),
  );

  async function remove(id: string) {
    if (await onask(`¿Borrar del disco el modelo ${id}?`, "Borrar")) onrun({ type: "modelRemove", id }, `Borrando ${id}`);
  }
</script>

<div class="page wide">
  <div class="title">
    <h2>Modelos</h2>
    <EngineSwitch bind:engine />
  </div>
  <p class="lead">Los que ofrece gufo, y cuáles tienes descargados.</p>

  <div class="filters">
    <input type="search" placeholder="Buscar modelo" aria-label="Buscar modelo" bind:value={search} />
    <label class="check"><input type="checkbox" bind:checked={installedOnly} /> Solo descargados</label>
    <button type="button" onclick={() => onrun({ type: "modelUpdate" }, "Actualizando modelos")} disabled={busy || !listing.items.length}>Actualizar</button>
    <button type="button" onclick={onreload} disabled={listing.loading}>Recargar</button>
  </div>

  {#if listing.error}<p class="error" role="alert">{listing.error}</p>{/if}
  {#if listing.loading}<p class="hint">Cargando…</p>{/if}
  {#if !listing.loading && !listing.error && !shown.length}<p class="hint">No hay modelos que mostrar.</p>{/if}

  <ul class="cards">
    {#each shown as model (model.id)}
      {const modality = $derived(modalityOfModel(model.id, listing.items))}
      <li class="card">
        <div class="head">
          <strong>{model.id}</strong>
          <span class={["tag", { ok: isInstalled(model), wait: model.status === "update available" }]}>
            {model.status === "installed"
              ? "Descargado"
              : model.status === "update available"
                ? "Hay actualización"
                : model.status === "available"
                  ? "Disponible"
                  : model.status === "extension not installed"
                    ? "Falta la extensión"
                    : "Instalado"}
          </span>
        </div>
        <p>{model.description}</p>
        <p class="hint">{[modality && modalityNames[modality], size(model.bytes), model.license, model.extension].filter(Boolean).join(" · ")}</p>
        <div class="actions">
          {#if model.status === "extension not installed"}
            <button type="button" onclick={() => onextension(model.extension)} disabled={busy}>Instalar extensión</button>
          {:else if isInstalled(model)}
            <button type="button" class="ghost" onclick={() => remove(model.id)} disabled={busy}>Borrar</button>
            <button type="button" class="ghost" onclick={() => onrun({ type: "modelVerify", id: model.id }, `Verificando ${model.id}`)} disabled={busy}>Verificar</button>
            {#if model.status === "update available"}
              <button type="button" onclick={() => onrun({ type: "modelInstall", id: model.id }, `Actualizando ${model.id}`)} disabled={busy}>Actualizar</button>
            {/if}
            <button type="button" class="primary" onclick={() => onuse(model.id)}>Usar</button>
          {:else if model.downloadable}
            <button type="button" class="primary" onclick={() => onrun({ type: "modelInstall", id: model.id }, `Descargando ${model.id}`)} disabled={busy}>Descargar</button>
          {:else}
            <span class="hint">Sin descarga: pasa la ruta de sus pesos.</span>
          {/if}
        </div>
      </li>
    {/each}
  </ul>
</div>
