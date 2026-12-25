<script lang="ts">
  import type { Status } from "./api";
  import type { Settings } from "./settings";

  let {
    form = $bindable(),
    status,
    busy,
    error,
    onconnect,
    ondisconnect,
  }: {
    form: Settings["connection"];
    status: Status | null;
    busy: boolean;
    error: string;
    onconnect: () => void;
    ondisconnect: () => void;
  } = $props();

  const modes = [
    ["local", "En este equipo"],
    ["ssh", "Remota por SSH"],
    ["url", "Remota por URL"],
  ] as const;

  function submit(event: SubmitEvent) {
    event.preventDefault();
    onconnect();
  }
</script>

<div class="page">
  <h2>Conexión</h2>
  <p class="lead">Elige dónde está gufo.</p>

  <form class="card" onsubmit={submit}>
    <fieldset disabled={status !== null || busy}>
      <div class="segmented" role="radiogroup" aria-label="Modo de conexión">
        {#each modes as [value, label]}
          <label class={{ active: form.mode === value }}>
            <input type="radio" name="mode" {value} bind:group={form.mode} />
            {label}
          </label>
        {/each}
      </div>

      {#if form.mode === "local"}
        <label>Puerto <input type="number" min="1" max="65535" required bind:value={form.port} /></label>
      {:else if form.mode === "ssh"}
        <label>
          Equipo
          <input required placeholder="usuario@equipo" autocapitalize="off" spellcheck="false" bind:value={form.destination} />
        </label>
        <div class="row">
          <label>Puerto SSH <input type="number" min="1" max="65535" placeholder="22" bind:value={form.sshPort} /></label>
          <label>Puerto de gufo <input type="number" min="1" max="65535" required bind:value={form.remotePort} /></label>
        </div>
        <p class="hint">Usa tu clave SSH: la app no pide contraseñas.</p>
      {:else}
        <label>URL <input type="url" required placeholder="https://gufo.ejemplo.lan" bind:value={form.baseUrl} /></label>
        <p class="hint">Gufo no tiene autenticación. Usa solo una red privada o VPN.</p>
      {/if}
    </fieldset>

    {#if error}<p class="error" role="alert">{error}</p>{/if}
    <div class="actions">
      {#if status === null}
        <button class="primary" type="submit" disabled={busy}>{busy ? "Conectando…" : "Conectar"}</button>
      {:else}
        <button type="button" onclick={ondisconnect}>Desconectar</button>
      {/if}
    </div>
  </form>
</div>
