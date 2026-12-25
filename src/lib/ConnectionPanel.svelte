<script lang="ts">
  import type { Profile, Status } from "./api";

  let {
    status,
    busy,
    onconnect,
    ondisconnect,
  }: {
    status: Status | null;
    busy: boolean;
    onconnect: (profile: Profile) => void;
    ondisconnect: () => void;
  } = $props();

  const STORAGE_KEY = "gufo-desktop.connection";
  const defaults = {
    mode: "local" as Profile["mode"],
    port: 8080,
    destination: "",
    sshPort: null as number | null,
    remotePort: 8080,
    baseUrl: "",
  };

  function load(): typeof defaults {
    try {
      return { ...defaults, ...JSON.parse(localStorage.getItem(STORAGE_KEY) ?? "{}") };
    } catch {
      return { ...defaults };
    }
  }

  let form = $state(load());

  function submit(event: SubmitEvent) {
    event.preventDefault();
    localStorage.setItem(STORAGE_KEY, JSON.stringify(form));
    if (form.mode === "local") {
      onconnect({ mode: "local", port: form.port });
    } else if (form.mode === "ssh") {
      const { destination, sshPort, remotePort } = form;
      onconnect({ mode: "ssh", destination, sshPort: sshPort || null, remotePort });
    } else {
      onconnect({ mode: "url", baseUrl: form.baseUrl });
    }
  }
</script>

<aside>
  <h1>Gufo</h1>
  <form onsubmit={submit}>
    <label>
      Conexión
      <select bind:value={form.mode} disabled={status !== null || busy}>
        <option value="local">En este equipo</option>
        <option value="ssh">Remota por SSH</option>
        <option value="url">Remota por URL</option>
      </select>
    </label>

    <fieldset disabled={status !== null || busy}>
      {#if form.mode === "local"}
        <label>Puerto <input type="number" min="1" max="65535" required bind:value={form.port} /></label>
      {:else if form.mode === "ssh"}
        <label>
          Equipo
          <input required placeholder="usuario@equipo" autocapitalize="off" spellcheck="false" bind:value={form.destination} />
        </label>
        <label>Puerto SSH <input type="number" min="1" max="65535" placeholder="22" bind:value={form.sshPort} /></label>
        <label>Puerto de gufo <input type="number" min="1" max="65535" required bind:value={form.remotePort} /></label>
        <p class="hint">Usa tu clave SSH: la app no pide contraseñas.</p>
      {:else}
        <label>
          URL
          <input type="url" required placeholder="https://gufo.ejemplo.lan" bind:value={form.baseUrl} />
        </label>
        <p class="hint">Gufo no tiene autenticación. Usa solo una red privada o VPN.</p>
      {/if}
    </fieldset>

    {#if status === null}
      <button type="submit" disabled={busy}>{busy ? "Conectando…" : "Conectar"}</button>
    {:else}
      <button type="button" onclick={ondisconnect}>Desconectar</button>
    {/if}
  </form>

  <div class="status" role="status">
    {#if status?.state === "ready"}
      <span class="dot ok"></span> Listo
    {:else if status?.state === "loading"}
      <span class="dot wait"></span> {status.message}
      <progress value={status.progress} max="1"></progress>
    {:else if status?.state === "offline"}
      <span class="dot bad"></span> Sin conexión
      <p class="hint">{status.message}</p>
    {:else}
      <span class="dot"></span> Desconectado
    {/if}
  </div>
</aside>
