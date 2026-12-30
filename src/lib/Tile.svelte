<script lang="ts">
  /** A coloured initial that tells model families apart without their logos. */
  let { name, large = false }: { name: string; large?: boolean } = $props();
  const family = $derived(name.match(/[a-z]+/i)?.[0].toLowerCase() ?? name);
  const hue = $derived([...family].reduce((h, c) => (h * 31 + c.charCodeAt(0)) % 360, 7));
</script>

<span class={["tile", { large }]} style="--hue: {hue}" aria-hidden="true">{family.slice(0, 1).toUpperCase()}</span>
