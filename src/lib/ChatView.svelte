<script lang="ts">
  import { tick } from "svelte";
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
    onask,
  }: {
    models: Model[];
    settings: Settings["chat"];
    turns: Turn[];
    activeId: number | null;
    chatId: string;
    onask: (message: string, confirm: string) => Promise<boolean>;
  } = $props();

  let historyOpen = $state(false);
  let saved = $state<Summary[]>([]);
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

  async function refresh() {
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
      if (historyOpen) await refresh();
    } catch (cause) {
      notice = String(cause);
    }
  }

  export function toggleHistory() {
    historyOpen = !historyOpen;
    notice = "";
    if (historyOpen) refresh();
  }

  let loads = 0;

  async function open(id: string) {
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

  async function remove({ id, title }: Summary) {
    if (!(await onask(`¿Borrar «${title}»? No se puede deshacer.`, "Borrar"))) return;
    if (id === chatId) {
      if (activeId !== null) return;
      turns = [];
      chatId = newChatId();
    }
    try {
      await deleteChat(id);
    } catch (cause) {
      notice = String(cause);
    }
    await refresh();
  }

  export async function exportChat() {
    if (!turns.length) return;
    try {
      const name = chatTitle(turns).replace(/[^\p{L}\p{N}]+/gu, "-").replace(/^-|-$/g, "") || "conversacion";
      notice = `Exportada en ${await saveFile(`${name}.md`, encodeBase64(toMarkdown(turns)))}`;
    } catch (cause) {
      notice = String(cause);
    }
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

<div class="chat-layout">
  {#if historyOpen}
    <aside class="history" aria-label="Conversaciones">
      {#each saved as entry (entry.id)}
        <div class={["entry", { active: entry.id === chatId }]}>
          <button type="button" class="ghost title-button" disabled={activeId !== null} title={new Date(entry.updated).toLocaleString()} onclick={() => open(entry.id)}>{entry.title}</button>
          <button type="button" class="ghost" aria-label="Borrar {entry.title}" disabled={activeId !== null && entry.id === chatId} onclick={() => remove(entry)}><Icon name="close" /></button>
        </div>
      {:else}
        <p class="hint">Todavía no hay conversaciones guardadas.</p>
      {/each}
    </aside>
  {/if}
  <div class={["chat", { empty: !turns.length }]}>
    <header class="chat-actions">
      <button type="button" class="ghost" aria-pressed={historyOpen} onclick={toggleHistory}>Conversaciones</button>
      {#if notice}<span class="hint" role="status">{notice}</span>{/if}
      <button type="button" class="ghost" disabled={!turns.length} onclick={exportChat}>Exportar .md</button>
    </header>
  {#if turns.length}
    <section bind:this={log} aria-live="polite">
      <div class="column">
        {#each turns as turn}
          <article class={turn.role}>
            {#if turn.reasoning}
              <details>
                <summary>Razonamiento</summary>
                <p>{turn.reasoning}</p>
              </details>
            {/if}
            {#if turn.content}
              {#if turn.role === "assistant"}<Markdown text={turn.content} />{:else}<p>{turn.content}</p>{/if}
            {/if}
            {#if turn.note}<p class="error">{turn.note}</p>{/if}
          </article>
        {/each}
      </div>
    </section>
  {:else}
    <h2 class="greeting"><img src={mark} alt="" width="44" height="44" /> ¿En qué te ayudo?</h2>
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
        <select aria-label="Modelo" value={model} onchange={(e) => (chosen = e.currentTarget.value)} disabled={!models.length}>
          {#if !models.length}<option value="">Sin modelo</option>{/if}
          {#each models as m (m.id)}
            <option value={m.id}>{m.id}</option>
          {/each}
        </select>
        {#if activeId !== null}
          <button type="button" class="round" aria-label="Detener" onclick={() => activeId !== null && cancelChat(activeId)}><Icon name="stop" /></button>
        {:else}
          <button type="button" class="round" aria-label="Enviar" onclick={send} disabled={!model || !draft.trim()}><Icon name="send" /></button>
        {/if}
      </div>
    </div>
  </div>
</div>
</div>
