<script lang="ts">
  import Icon from "./Icon.svelte";

  let {
    items,
    loading,
    error,
    busy,
    onreload,
    onstart,
  }: {
    /** `blocked` says why it cannot be started now; empty when it can. */
    items: { id: string; detail: string; label: string; blocked: string }[];
    loading: boolean;
    error: string;
    busy: boolean;
    onreload: () => void;
    onstart: (id: string) => void;
  } = $props();
</script>

<div class="card">
  <header class="card-head"><span class="badge-icon"><Icon name="box" /></span><div><h3>Disponibles</h3><p>Modelos descargados, listos para arrancar.</p></div></header>
  <ul class="switches">
    {#each items as item (item.id)}
      <li>
        <span>{item.id} <small class="hint">{item.blocked || item.detail}</small></span>
        <button type="button" onclick={() => onstart(item.id)} disabled={busy || item.blocked !== ""}><Icon name="play" /> {item.label}</button>
      </li>
    {:else}
      {#if !error}
        <li><span class="hint">{loading ? "Cargando modelos…" : "No hay modelos instalados sin arrancar."}</span></li>
      {/if}
    {/each}
  </ul>
  {#if error}<p class="error" role="alert">{error}</p>{/if}
  <div class="buttons" style="margin-top: 12px">
    <button type="button" onclick={onreload} disabled={loading}>Actualizar lista</button>
  </div>
</div>
