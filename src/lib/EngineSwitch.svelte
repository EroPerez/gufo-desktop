<script lang="ts">
  import type { EngineKind } from "./api";

  let { engine = $bindable(), running = {} }: { engine: EngineKind; running?: Partial<Record<EngineKind, boolean>> } = $props();
</script>

<div class="segmented compact" role="group" aria-label="Motor">
  {#each [["gufo", "gufo"], ["strix", "strix-serve"]] as const as [value, label]}
    <button type="button" class={{ active: engine === value }} aria-pressed={engine === value} onclick={() => (engine = value)}>
      {label}
      {#if running[value]}<span class="dot ok"></span>{/if}
    </button>
  {/each}
</div>
