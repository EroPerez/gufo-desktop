<script lang="ts">
  import { tick } from "svelte";
  import { cancelChat, chat, type Model } from "./api";
  import type { Settings } from "./settings";
  import { applyEvent, emptyAnswer, history, userTurn, type Turn } from "./chat";
  import Icon from "./Icon.svelte";
  import mark from "./mark.svg";

  let {
    models,
    settings,
    turns = $bindable(),
    activeId = $bindable(),
  }: { models: Model[]; settings: Settings["chat"]; turns: Turn[]; activeId: number | null } = $props();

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
            {#if turn.content}<p>{turn.content}</p>{/if}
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
