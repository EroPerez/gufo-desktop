<script lang="ts">
  import { tick } from "svelte";
  import { cancelChat, chat, type Model } from "./api";
  import { applyEvent, emptyAnswer, history, userTurn, type Turn } from "./chat";

  let { models }: { models: Model[] } = $props();

  let turns = $state<Turn[]>([]);
  let draft = $state("");
  let chosen = $state("");
  let activeId = $state<number | null>(null);
  let log: HTMLElement;
  let nextId = 1;

  const model = $derived(models.some((m) => m.id === chosen) ? chosen : (models[0]?.id ?? ""));

  async function scrollDown() {
    const atBottom = log.scrollHeight - log.scrollTop - log.clientHeight < 80;
    await tick();
    if (atBottom) log.scrollTop = log.scrollHeight;
  }

  async function send() {
    const text = draft.trim();
    if (!text || !model || activeId !== null) return;
    draft = "";
    turns.push(userTurn(text));
    const messages = history(turns);
    const answer = turns.push(emptyAnswer()) - 1;
    const id = nextId++;
    activeId = id;
    await tick();
    log.scrollTop = log.scrollHeight;
    try {
      await chat(id, model, messages, (event) => {
        turns[answer] = applyEvent(turns[answer], event);
        scrollDown();
      });
    } catch (error) {
      turns[answer].note = String(error);
    } finally {
      activeId = null;
    }
  }

  function onkeydown(event: KeyboardEvent) {
    if (event.key === "Enter" && !event.shiftKey && !event.isComposing) {
      event.preventDefault();
      send();
    }
  }
</script>

<main>
  <header>
    <label>
      Modelo
      <select value={model} onchange={(e) => (chosen = e.currentTarget.value)} disabled={!models.length}>
        {#each models as m (m.id)}
          <option value={m.id}>{m.id}</option>
        {/each}
      </select>
    </label>
    <button type="button" onclick={() => (turns = [])} disabled={activeId !== null || !turns.length}>
      Nuevo chat
    </button>
  </header>

  <section bind:this={log} aria-live="polite">
    {#if !turns.length}
      <p class="hint">{models.length ? "Escribe un mensaje para empezar." : "Conéctate a un servidor gufo."}</p>
    {/if}
    {#each turns as turn}
      <article class={turn.role}>
        {#if turn.reasoning}
          <details>
            <summary>Razonamiento</summary>
            <p>{turn.reasoning}</p>
          </details>
        {/if}
        {#if turn.content}<p>{turn.content}</p>{/if}
        {#if turn.note}<p class="note">{turn.note}</p>{/if}
      </article>
    {/each}
  </section>

  <footer>
    <textarea
      rows="3"
      placeholder="Mensaje (Enter envía, Mayús+Enter salta de línea)"
      aria-label="Mensaje"
      bind:value={draft}
      {onkeydown}
    ></textarea>
    {#if activeId !== null}
      <button type="button" onclick={() => activeId !== null && cancelChat(activeId)}>Detener</button>
    {:else}
      <button type="button" onclick={send} disabled={!model || !draft.trim()}>Enviar</button>
    {/if}
  </footer>
</main>
