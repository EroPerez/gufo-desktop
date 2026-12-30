<script lang="ts">
  import type { Action, EngineKind } from "./api";
  import { isInstalled, size, type CatalogModel } from "./catalog";
  import EngineSwitch from "./EngineSwitch.svelte";
  import Icon from "./Icon.svelte";
  import type { Listing } from "./listing";
  import Tile from "./Tile.svelte";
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

  let selected = $state("");
  const current = $derived(shown.find((m) => m.id === selected) ?? shown[0]);

  const labels: Record<string, string> = {
    installed: "Descargado",
    "update available": "Hay actualización",
    available: "Disponible",
    "extension not installed": "Falta la extensión",
  };
  const label = (status: string) => labels[status] ?? "Instalado";
  const tone = (m: CatalogModel) => ({ ok: isInstalled(m), wait: m.status === "update available" });
  const modalityName = (m: CatalogModel) => {
    const found = modalityOfModel(m.id, listing.items);
    return found ? modalityNames[found] : "";
  };

  async function remove(id: string) {
    if (await onask(`¿Borrar del disco el modelo ${id}?`, "Borrar")) onrun({ type: "modelRemove", id }, `Borrando ${id}`);
  }
</script>

<div class="page hub">
  <div class="title">
    <div>
      <h2>Modelos</h2>
      <p class="lead">Los que ofrece gufo, y cuáles tienes descargados.</p>
    </div>
    <EngineSwitch bind:engine />
  </div>

  <div class="filters">
    <div class="segmented compact" role="group" aria-label="Qué modelos mostrar">
      <button type="button" class={{ active: !installedOnly }} aria-pressed={!installedOnly} onclick={() => (installedOnly = false)}>Catálogo</button>
      <button type="button" class={{ active: installedOnly }} aria-pressed={installedOnly} onclick={() => (installedOnly = true)}>Descargados</button>
    </div>
    <span class="search"><Icon name="search" /><input type="search" placeholder="Buscar modelo" aria-label="Buscar modelo" bind:value={search} /></span>
    <button type="button" onclick={() => onrun({ type: "modelUpdate" }, "Actualizando modelos")} disabled={busy || !listing.items.length}>Actualizar</button>
    <button type="button" onclick={onreload} disabled={listing.loading}>Recargar</button>
  </div>

  {#if listing.error}<p class="error" role="alert">{listing.error}</p>{/if}
  {#if listing.loading}<p class="hint">Cargando…</p>{/if}
  {#if !listing.loading && !listing.error && !shown.length}<p class="blank">No hay modelos que mostrar.</p>{/if}

  {#if current}
    <div class="split">
      <ul class="rows" aria-label="Modelos">
        {#each shown as model (model.id)}
          <li>
            <button type="button" class={["model-row", { active: model.id === current.id }]} aria-pressed={model.id === current.id} onclick={() => (selected = model.id)}>
              <Tile name={model.id} />
              <span class="what">
                <strong>{model.id}</strong>
                <small>{modalityName(model) || model.extension}</small>
              </span>
              <span class="meta">
                <span class={["dot", tone(model)]} title={label(model.status)}></span>
                <small>{size(model.bytes)}</small>
              </span>
            </button>
          </li>
        {/each}
      </ul>

      <article class="detail">
        <header>
          <Tile name={current.id} large />
          <div>
            <h3>{current.id}</h3>
            <span class={["tag", tone(current)]}>{label(current.status)}</span>
          </div>
        </header>
        <p>{current.description}</p>
        <ul class="chips">
          {#if modalityName(current)}<li><Icon name="tools" /> {modalityName(current)}</li>{/if}
          {#if current.bytes}<li><Icon name="server" /> {size(current.bytes)}</li>{/if}
          {#if current.license}<li><Icon name="file" /> {current.license}</li>{/if}
          {#if current.extension}<li><Icon name="puzzle" /> {current.extension}</li>{/if}
        </ul>
        <div class="actions">
          {#if current.status === "extension not installed"}
            <button type="button" class="primary" onclick={() => onextension(current.extension)} disabled={busy}>Instalar extensión</button>
          {:else if isInstalled(current)}
            <button type="button" class="primary" onclick={() => onuse(current.id)}><Icon name="play" /> Usar</button>
            {#if current.status === "update available"}
              <button type="button" onclick={() => onrun({ type: "modelInstall", id: current.id }, `Actualizando ${current.id}`)} disabled={busy}>Actualizar</button>
            {/if}
            <button type="button" onclick={() => onrun({ type: "modelVerify", id: current.id }, `Verificando ${current.id}`)} disabled={busy}>Verificar</button>
            <button type="button" class="ghost danger" onclick={() => remove(current.id)} disabled={busy}>Borrar</button>
          {:else if current.downloadable}
            <button type="button" class="primary" onclick={() => onrun({ type: "modelInstall", id: current.id }, `Descargando ${current.id}`)} disabled={busy}><Icon name="download" /> Descargar</button>
          {:else}
            <span class="hint">Sin descarga: pasa la ruta de sus pesos.</span>
          {/if}
        </div>
      </article>
    </div>
  {/if}
</div>
