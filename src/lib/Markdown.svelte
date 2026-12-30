<script lang="ts">
  import { openLink } from "./api";
  import { isExternal, renderMarkdown } from "./markdown";

  let {
    text,
    onsave,
    oncopy,
  }: {
    text: string;
    onsave: (name: string, content: string) => Promise<boolean>;
    oncopy: (content: string) => Promise<boolean>;
  } = $props();
  const html = $derived(renderMarkdown(text));

  /** The buttons of a code block. */
  async function act(button: HTMLButtonElement) {
    const content = button.closest(".code-block")?.querySelector("code")?.textContent ?? "";
    const { action, name = "" } = button.dataset;
    if (!(await (action === "copy" ? oncopy(content) : onsave(name, content)))) return;
    const label = action === "copy" ? "Copiar" : "Descargar";
    button.textContent = action === "copy" ? "Copiado" : "Guardado";
    setTimeout(() => (button.textContent = label), 1500);
  }

  /** A link must never replace the app with a web page. */
  function follow(event: MouseEvent) {
    // Of the other buttons only the middle one opens; the right one is a menu.
    if (event.type === "auxclick" && event.button !== 1) return;
    const button = (event.target as HTMLElement).closest<HTMLButtonElement>("button[data-action]");
    if (button) return void (event.type === "click" && act(button));
    const link = (event.target as HTMLElement).closest("a");
    if (!link) return;
    event.preventDefault();
    const href = link.getAttribute("href") ?? "";
    if (isExternal(href)) openLink(href);
  }
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="markdown" onclick={follow} onauxclick={follow}>{@html html}</div>
