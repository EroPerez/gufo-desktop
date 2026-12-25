<script lang="ts">
  import { openUrl } from "@tauri-apps/plugin-opener";
  import { isExternal, renderMarkdown } from "./markdown";

  let { text }: { text: string } = $props();
  const html = $derived(renderMarkdown(text));

  /** A link must never replace the app with a web page. */
  function follow(event: MouseEvent) {
    // Of the other buttons only the middle one opens; the right one is a menu.
    if (event.type === "auxclick" && event.button !== 1) return;
    const link = (event.target as HTMLElement).closest("a");
    if (!link) return;
    event.preventDefault();
    const href = link.getAttribute("href") ?? "";
    if (isExternal(href)) openUrl(href);
  }
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="markdown" onclick={follow} onauxclick={follow}>{@html html}</div>
