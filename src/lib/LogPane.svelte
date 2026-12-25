<script lang="ts">
  import Icon from "./Icon.svelte";
  import type { ServerLog } from "./log";
  import type { Snippet } from "svelte";

  let {
    log,
    visible,
    idle = "Detenido",
    empty = "Aquí aparecerán los logs.",
    controls,
  }: { log: ServerLog; visible: boolean; idle?: string; empty?: string; controls?: Snippet } = $props();

  let output = $state<HTMLElement>();
  let copied = $state(false);
  /** Whether to keep the newest line in sight: until the user scrolls up. */
  let follow = true;

  function onscroll() {
    if (output) follow = output.scrollHeight - output.scrollTop - output.clientHeight < 40;
  }

  $effect(() => {
    log.next;
    if (visible && follow && output) output.scrollTop = output.scrollHeight;
  });

  async function copy() {
    await navigator.clipboard.writeText(log.lines.join("\n"));
    copied = true;
    setTimeout(() => (copied = false), 1500);
  }
</script>

<div class="card logs">
  <header>
    <span>
      <span class={["dot", { ok: log.running || log.ok, bad: !log.running && !log.ok && log.exit }]}></span>
      {log.running ? "En marcha" : (log.exit ?? idle)}
    </span>
    <span class="group">
      <button type="button" class="ghost" onclick={copy} disabled={!log.lines.length}>
        <Icon name="copy" /> {copied ? "Copiado" : "Copiar"}
      </button>
      {@render controls?.()}
    </span>
  </header>
  <pre bind:this={output} {onscroll} aria-label="Salida">{log.lines.join("\n") || empty}</pre>
</div>
