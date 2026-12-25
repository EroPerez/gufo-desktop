<script lang="ts">
  import { connect, disconnect, getStatus, type Model, type Profile, type Status } from "./lib/api";
  import ChatView from "./lib/ChatView.svelte";
  import ConnectionPanel from "./lib/ConnectionPanel.svelte";

  let status = $state<Status | null>(null);
  let busy = $state(false);
  let error = $state("");
  /** Changes on every connect and disconnect, to discard late status answers. */
  let generation = 0;

  const models: Model[] = $derived(status?.state === "ready" ? status.models : []);

  async function onconnect(profile: Profile) {
    const mine = ++generation;
    busy = true;
    error = "";
    try {
      const next = await connect(profile);
      if (mine === generation) status = next;
    } catch (cause) {
      error = String(cause);
    } finally {
      busy = false;
    }
  }

  async function ondisconnect() {
    generation++;
    status = null;
    await disconnect();
  }

  $effect(() => {
    if (status === null) return;
    const timer = setTimeout(
      async () => {
        const mine = generation;
        const next = await getStatus();
        if (mine === generation) status = next;
      },
      status.state === "ready" ? 5000 : 1000,
    );
    return () => clearTimeout(timer);
  });
</script>

<div class="layout">
  <div class="side">
    <ConnectionPanel {status} {busy} {onconnect} {ondisconnect} />
    {#if error}<p class="note" role="alert">{error}</p>{/if}
  </div>
  <ChatView {models} />
</div>
