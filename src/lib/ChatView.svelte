<script lang="ts">
  import { onMount, tick } from "svelte";
  import { cancelChat, chat, saveFile, type Model } from "./api";
  import type { Settings } from "./settings";
  import { applyEvent, emptyAnswer, history, userTurn, type Turn } from "./chat";
  import { chatTitle, deleteChat, encodeBase64, listChats, loadChat, newChatId, saveChat, toMarkdown, type Summary } from "./chats";
  import Icon from "./Icon.svelte";
  import Markdown from "./Markdown.svelte";
  import mark from "./mark.svg";

  let {
    models,
    settings,
    turns = $bindable(),
    activeId = $bindable(),
    chatId = $bindable(),
    saved = $bindable(),
    onask,
    onnavigate,
  }: {
    models: Model[];
    settings: Settings["chat"];
    turns: Turn[];
    activeId: number | null;
    chatId: string;
    saved: Summary[];
    onnavigate: (to: "chat" | "models" | "server") => void;
    onask: (message: string, confirm: string) => Promise<boolean>;
  } = $props();

  /** What happened to the last save, load or export. */
  let notice = $state("");

  let draft = $state("");
  let chosen = $state("");
  let log = $state<HTMLElement>();
  let nextId = 1;

  const model = $derived(models.some((m) => m.id === chosen) ? chosen : (models[0]?.id ?? ""));

  async function scrollDown() {
    if (!log) return;
    const atBottom = log.scrollHeight - log.scrollTop - log.clientHeight < 80;
    await tick();
    if (atBottom) log.scrollTop = log.scrollHeight;
  }

  export async function refresh() {
    try {
      saved = await listChats();
    } catch (cause) {
      notice = String(cause);
    }
  }

  async function keep(id: string) {
    if (!turns.length) return;
    try {
      await saveChat(id, { title: chatTitle(turns), turns: $state.snapshot(turns) });
      await refresh();
    } catch (cause) {
      notice = String(cause);
    }
  }

  onMount(() => void refresh());

  let loads = 0;

  export async function open(id: string) {
    if (activeId !== null || id === chatId) return;
    const load = ++loads;
    const from = chatId;
    try {
      const chat = await loadChat(id);
      // While the file was read, an answer may have started, or another
      // conversation been chosen.
      if (activeId !== null || load !== loads || chatId !== from) return;
      turns = chat.turns;
      chatId = id;
      notice = "";
      await tick();
      if (log) log.scrollTop = log.scrollHeight;
    } catch (cause) {
      notice = String(cause);
    }
  }

  export async function remove({ id, title }: Summary) {
    if (!(await onask(`¿Borrar «${title}»? No se puede deshacer.`, "Borrar"))) return;
    let cleared: { turns: Turn[]; placeholder: string } | null = null;
    if (id === chatId) {
      if (activeId !== null) return;
      // Cleared before deleting, so nothing sent meanwhile saves it again.
      const previous = turns;
      turns = [];
      chatId = newChatId();
      cleared = { turns: previous, placeholder: chatId };
    }
    try {
      await deleteChat(id);
    } catch (cause) {
      notice = String(cause);
      // Still on disk: back on screen, unless something else is there by now.
      if (cleared && chatId === cleared.placeholder && activeId === null && !turns.length) {
        turns = cleared.turns;
        chatId = id;
      }
      // Deleting starts in the sidebar, from any view: the error shows here.
      onnavigate("chat");
    }
    await refresh();
  }

  /** Saves text in Downloads and says where, or why not. */
  async function download(name: string, content: string): Promise<boolean> {
    try {
      notice = `Guardado en ${await saveFile(name, encodeBase64(content))}`;
      return true;
    } catch (cause) {
      notice = String(cause);
      return false;
    }
  }

  async function copy(content: string): Promise<boolean> {
    try {
      await navigator.clipboard.writeText(content);
      return true;
    } catch (cause) {
      notice = `No se pudo copiar: ${cause}`;
      return false;
    }
  }

  const slug = (title: string) => title.replace(/[^\p{L}\p{N}]+/gu, "-").replace(/^-|-$/g, "");

  export async function exportChat() {
    if (turns.length) await download(`${slug(chatTitle(turns)) || "conversacion"}.md`, toMarkdown(turns));
  }

  async function send() {
    const text = draft.trim();
    if (!text || !model || activeId !== null) return;
    draft = "";
    turns.push(userTurn(text));
    const { system, temperature, maxTokens, reasoningEffort } = settings;
    const messages = history(turns);
    if (system.trim()) messages.unshift({ role: "system", content: system });
    const options = { temperature, maxTokens, reasoningEffort: reasoningEffort || null };
    const answer = turns.push(emptyAnswer()) - 1;
    const id = nextId++;
    activeId = id;
    const kept = chatId;
    notice = "";
    keep(kept);
    await tick();
    if (log) log.scrollTop = log.scrollHeight;
    try {
      await chat(id, model, messages, options, (event) => {
        turns[answer] = applyEvent(turns[answer], event);
        scrollDown();
      });
    } catch (error) {
      turns[answer].note = String(error);
    } finally {
      activeId = null;
      keep(kept);
    }
  }

  function onkeydown(event: KeyboardEvent) {
    if (event.key === "Enter" && !event.shiftKey && !event.isComposing) {
      event.preventDefault();
      send();
    }
  }
</script>

<div class={["chat", { empty: !turns.length }]}>
  {#if turns.length || notice}
    <header class="chat-actions">
      <strong class="chat-title">{turns.length ? chatTitle(turns) : ""}</strong>
      {#if notice}<span class="hint" role="status">{notice}</span>{/if}
      <button type="button" class="icon-button" aria-label="Exportar .md" title="Exportar .md" disabled={!turns.length} onclick={exportChat}><Icon name="download" /></button>
    </header>
  {/if}
  {#if turns.length}
    <section bind:this={log} aria-live="polite">
      <div class="column">
        {#each turns as turn}
          <article class={turn.role}>
            {#if turn.reasoning}
              <details class="reasoning">
                <summary><Icon name="brain" /> Razonamiento</summary>
                <p>{turn.reasoning}</p>
              </details>
            {/if}
            {#if turn.content}
              {#if turn.role === "assistant"}<Markdown text={turn.content} onsave={download} oncopy={copy} />{:else}<p>{turn.content}</p>{/if}
            {/if}
            {#if turn.note}<p class="error">{turn.note}</p>{/if}
            {#if turn.role === "assistant" && turn.content}
              <div class="answer-actions">
                <button type="button" class="icon-button" aria-label="Copiar respuesta" title="Copiar respuesta" onclick={() => copy(turn.content)}><Icon name="copy" /></button>
                <button type="button" class="icon-button" aria-label="Descargar respuesta (.md)" title="Descargar respuesta (.md)" onclick={() => download(`${slug(chatTitle(turns)) || "respuesta"}-respuesta.md`, turn.content)}><Icon name="download" /></button>
              </div>
            {/if}
          </article>
        {/each}
      </div>
    </section>
  {:else}
    <h2 class="greeting"><img src={mark} alt="" width="42" height="42" /> ¿En qué te ayudo?</h2>
  {/if}

  <div class="column composer-area">
    <div class="composer">
      <textarea
        rows="2"
        placeholder={models.length ? "Pregunta lo que quieras" : "Conecta o arranca un servidor para empezar"}
        aria-label="Mensaje"
        bind:value={draft}
        {onkeydown}
      ></textarea>
      <div class="toolbar">
        <label class={["chip", { on: settings.reasoningEffort !== "" && settings.reasoningEffort !== "none" }]} title="Esfuerzo de razonamiento">
          <Icon name="brain" />
          <select aria-label="Esfuerzo de razonamiento" bind:value={settings.reasoningEffort}>
            <option value="">Razonamiento</option>
            <option value="none">Sin razonar</option>
            <option value="low">Bajo</option>
            <option value="medium">Medio</option>
            <option value="high">Alto</option>
          </select>
        </label>
        <label class="chip model">
          <Icon name="box" />
          <select aria-label="Modelo" value={model} onchange={(e) => (chosen = e.currentTarget.value)} disabled={!models.length}>
            {#if !models.length}<option value="">Sin modelo</option>{/if}
            {#each models as m (m.id)}
              <option value={m.id}>{m.id}</option>
            {/each}
          </select>
        </label>
        {#if activeId !== null}
          <button type="button" class="round" aria-label="Detener" onclick={() => activeId !== null && cancelChat(activeId)}><Icon name="stop" /></button>
        {:else}
          <button type="button" class="round" aria-label="Enviar" onclick={send} disabled={!model || !draft.trim()}><Icon name="send" /></button>
        {/if}
      </div>
    </div>
    {#if !turns.length && !models.length}
      <div class="starters">
        <button type="button" onclick={() => onnavigate("models")}><Icon name="box" /> Ver modelos</button>
        <button type="button" onclick={() => onnavigate("server")}><Icon name="play" /> Arrancar un servidor</button>
      </div>
    {/if}
  </div>
</div>
