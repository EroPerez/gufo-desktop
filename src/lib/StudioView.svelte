<script lang="ts">
  import { untrack } from "svelte";
  import Icon from "./Icon.svelte";
  import { apiRequest, cancelChat, saveFile, speakLive, transcribeLive, type ApiResponse, type Profile, type Upload } from "./api";
  import {
    buildRequest, cosine, decodeJson, decodeText, extension, groupTasks, mimeType, modalityNames, parseTranscript, profileFor, hear, transcriptOf,
    portFor, explain, type Found,
    type Field, type Files, type Group, type Modality, type Task, type Utterance, type Values,
  } from "./studio";

  let {
    group,
    title,
    active = $bindable(),
    ports = $bindable(),
    profile,
    found,
    refresh,
    recording = $bindable(false),
  }: {
    group: Group;
    title: string;
    active: string;
    ports: Partial<Record<Modality, number | null>>;
    profile: () => Profile;
    /** The servers detected, and a fresh look for them. */
    found: Found[];
    refresh: () => Promise<Found[]>;
    /** Whether the microphone is open. */
    recording?: boolean;
  } = $props();

  interface Output {
    type: string;
    data: string;
    name: string;
    saved: string;
  }
  interface State {
    values: Values;
    files: Files;
    /** What the run is doing; empty when idle. */
    busy: string;
    error: string;
    outputs: Output[];
    text: string;
    segments: { start: number; end: number; text: string; speaker?: string }[];
    ranking: { score: number; document: string }[];
    similarity: { texts: string[]; dimensions: number; rows: number[][] } | null;
    voices: string[];
    /** Whether speech plays while it is generated. */
    stream: boolean;
  }

  const blank = (): State => ({
    values: {}, files: {}, busy: "", error: "", outputs: [], text: "", segments: [], ranking: [], similarity: null, voices: [], stream: true,
  });
  const tasks = $derived(groupTasks(group));
  const task = $derived(tasks.find((t) => t.id === active) ?? tasks[0]);
  // One state per task, so a job keeps running while another task is shown.
  let states = $state<Record<string, State>>(untrack(() => Object.fromEntries(groupTasks(group).map((t) => [t.id, blank()]))));
  const current = $derived(states[task.id]);

  let nextId = 1e9 + Math.floor(Math.random() * 1e9);
  /** The port of the connection itself; none for a server given by URL. */
  function connected(): number | null {
    const to = profile();
    return to.mode === "local" ? to.port : to.mode === "ssh" ? to.remotePort : null;
  }
  const detected = $derived(found.filter((f) => f.modality === task.modality));

  /** Where the modality is served now; it looks again so nothing is stale. */
  async function reach(modality: Modality) {
    const now = await refresh().catch(() => found);
    return profileFor(profile(), portFor(modality, ports[modality], now, connected()));
  }

  /** What to cancel, by task. */
  const running: Record<string, { request: number; job: string; stopped: boolean; target: Profile | null }> = {};

  function read(file: File): Promise<Upload> {
    return new Promise((resolve, reject) => {
      const reader = new FileReader();
      reader.onload = () => resolve({ field: "", name: file.name, mime: file.type, data: String(reader.result).split(",")[1] ?? "" });
      reader.onerror = () => reject(reader.error);
      reader.readAsDataURL(file);
    });
  }

  async function choose(state: State, field: Field, input: HTMLInputElement) {
    state.files[field.name] = await Promise.all([...(input.files ?? [])].map(read));
  }

  async function loadVoices() {
    const state = current;
    state.error = "";
    try {
      const target = await reach(task.modality);
      const reply = await apiRequest(++nextId, target, { method: "GET", path: "/v1/audio/voices" });
      state.voices = decodeJson(reply.body).voices ?? [];
    } catch (cause) {
      state.error = explain(String(cause), task.modality);
    }
  }

  function output(reply: ApiResponse, name: string): Output {
    const type = mimeType(reply.contentType);
    return { type, data: reply.body, name: `${name}.${extension(type)}`, saved: "" };
  }

  async function run(of: Task) {
    const state = states[of.id];
    Object.assign(state, { busy: "Enviando…", error: "", outputs: [], text: "", segments: [], ranking: [], similarity: null });
    const run = (running[of.id] = { request: 0, job: "", stopped: false, target: null as Profile | null });
    const call = (request: Parameters<typeof apiRequest>[2]) => {
      run.request = ++nextId;
      return apiRequest(run.request, run.target, request);
    };
    try {
      run.target = await reach(of.modality);
      if (run.stopped) return;
      if (of.result === "live") return await listen(state, run);
      const listed = decodeJson((await call({ method: "GET", path: "/v1/models" })).body);
      const request = buildRequest(of, state.values, state.files, listed.data?.[0]?.id ?? "");
      if (run.stopped) return;
      state.busy = "Generando…";
      let reply: ApiResponse;
      if (of.id === "speak" && state.stream) {
        run.request = ++nextId;
        reply = await speakLive(run.request, run.target, request.json, (event) => {
          if (event.type === "playing") state.busy = "Sonando…";
          else state.error = event.message;
        });
      } else reply = await call(request);
      await show(of, state, run, call, reply, request.json as Record<string, unknown> | undefined);
    } catch (cause) {
      // Stopping to listen still wants the last words, so their failure counts.
      if (!run.stopped || of.result === "live") state.error = explain(String(cause instanceof Error ? cause.message : cause), of.modality);
    } finally {
      if (running[of.id] === run) state.busy = "";
    }
  }

  async function listen(state: State, run: { request: number; stopped: boolean; target: Profile | null }) {
    let heard: Utterance[] = [];
    state.busy = "Conectando…";
    run.request = ++nextId;
    recording = true;
    try {
      await transcribeLive(run.request, run.target, String(state.values.language ?? "").trim(), (event) => {
        if (event.type === "listening") {
          if (!run.stopped) state.busy = "Escuchando…";
          return;
        }
        heard = hear(heard, event);
        state.text = transcriptOf(heard);
      });
    } finally {
      recording = false;
    }
  }

  /** Ends the recording; the last words still arrive. */
  async function stopListening(of: Task) {
    const run = running[of.id];
    if (!run) return;
    run.stopped = true;
    states[of.id].busy = "Terminando…";
    // The microphone closes at once, before the last words arrive.
    recording = false;
    await cancelChat(run.request);
  }

  async function show(
    of: Task,
    state: State,
    run: { job: string; stopped: boolean },
    call: (request: Parameters<typeof apiRequest>[2]) => Promise<ApiResponse>,
    reply: ApiResponse,
    sent: Record<string, unknown> | undefined,
  ) {
    const name = `gufo-${of.id}-${Date.now()}`;
    if (of.result === "audio") state.outputs = [output(reply, name)];
    else if (of.result === "json") state.text = JSON.stringify(decodeJson(reply.body), null, 2);
    else if (of.result === "transcript") {
      const { text, segments } = parseTranscript(decodeText(reply.body));
      state.text = text;
      state.segments = segments;
    } else if (of.result === "images") {
      state.outputs = decodeJson(reply.body).data.map((image: { b64_json: string }, i: number) => ({
        type: "image/png", data: image.b64_json, name: `${name}-${i + 1}.png`, saved: "",
      }));
    } else if (of.result === "rerank") {
      const documents = (sent?.documents ?? []) as string[];
      state.ranking = decodeJson(reply.body).results.map((r: { index: number; relevance_score: number }) => ({
        score: r.relevance_score, document: documents[r.index],
      }));
    } else if (of.result === "embeddings") {
      const vectors: number[][] = decodeJson(reply.body).data.map((d: { embedding: number[] }) => d.embedding);
      state.similarity = {
        texts: (sent?.input ?? []) as string[],
        dimensions: vectors[0]?.length ?? 0,
        rows: vectors.map((a) => vectors.map((b) => cosine(a, b))),
      };
    } else {
      let job = decodeJson(reply.body);
      run.job = `${of.path}/${encodeURIComponent(job.id)}`;
      // Stopped while the job was being created.
      if (run.stopped) return void (await call({ method: "DELETE", path: run.job }));
      while (job.status === "queued" || job.status === "in_progress") {
        state.busy = job.status === "queued" ? "En cola…" : `Generando… ${Math.round(job.progress ?? 0)} %`;
        await new Promise((resolve) => setTimeout(resolve, 2000));
        if (run.stopped) return;
        job = decodeJson((await call({ method: "GET", path: run.job })).body);
      }
      if (job.status !== "completed") throw new Error(job.error?.message ?? `La tarea terminó: ${job.status}`);
      state.busy = "Descargando…";
      state.outputs = [output(await call({ method: "GET", path: `${run.job}/content` }), name)];
    }
  }

  async function cancel(of: Task) {
    const run = running[of.id];
    if (!run) return;
    run.stopped = true;
    states[of.id].busy = "";
    // The request that creates a job is left to finish: without its answer there
    // is no id to delete, and the server would keep generating.
    if (of.result !== "job") await cancelChat(run.request);
    if (run.job) {
      try {
        await apiRequest(++nextId, run.target, { method: "DELETE", path: run.job });
      } catch (cause) {
        states[of.id].error = String(cause);
      }
    }
  }

  async function save(item: Output, state: State) {
    try {
      item.saved = await saveFile(item.name, item.data);
    } catch (cause) {
      state.error = String(cause);
    }
  }

  function submit(event: SubmitEvent) {
    event.preventDefault();
    run(task);
  }
</script>

<div class="page studio">
  <div class="title">
    <h2><span class="badge-icon"><Icon name={group} /></span> {title}</h2>
    <div class="segmented compact" role="group" aria-label="Tarea">
      {#each tasks as item}
        <button type="button" class={{ active: item.id === task.id }} aria-pressed={item.id === task.id} onclick={() => (active = item.id)}>{item.label}</button>
      {/each}
    </div>
  </div>
  <p class="lead">
    {#if detected.length > 0}
      <span class="dot ok"></span> Servidor «{modalityNames[task.modality]}» detectado:
      {detected.map((f) => `${f.model} (puerto ${f.port})`).join(", ")}
    {:else}
      <span class="dot wait"></span> No se detecta ningún servidor «{modalityNames[task.modality]}» (<code>gufo serve {task.modality}</code>): arráncalo en Servidor o con strix-serve, o indica su puerto.
    {/if}
  </p>

  <div class="workbench">
  <div class="controls">
  {#key task.id}
    <form class="card" onsubmit={submit}>
      <fieldset disabled={current.busy !== ""}>
        {#each task.fields as field (field.name)}
          <label>
            {field.label}
            {#if field.kind === "area" || field.kind === "lines"}
              <textarea rows={field.kind === "lines" ? 5 : 3} required={field.required} bind:value={current.values[field.name]}></textarea>
            {:else if field.kind === "select"}
              <select bind:value={() => current.values[field.name] ?? field.options?.[0], (v) => (current.values[field.name] = v)}>
                {#each field.options ?? [] as option}<option value={option}>{option || "automático"}</option>{/each}
              </select>
            {:else if field.kind === "file"}
              <input type="file" accept={field.accept} multiple={field.multiple} required={field.required && !current.files[field.name]?.length} onchange={(e) => choose(current, field, e.currentTarget)} />
              {#if current.files[field.name]?.length}<span class="hint">{current.files[field.name].map((f) => f.name).join(", ")}</span>{/if}
            {:else}
              <input type={field.kind === "number" ? "number" : "text"} step="any" spellcheck="false" list={field.name === "voice" ? "voices" : undefined} required={field.required} placeholder={field.placeholder} bind:value={current.values[field.name]} />
            {/if}
          </label>
          {#if field.name === "voice"}
            <datalist id="voices">{#each current.voices as voice}<option value={voice}></option>{/each}</datalist>
            <div class="buttons">
              <button type="button" onclick={loadVoices}>Ver voces del modelo</button>
              {#each current.voices as voice}<button type="button" class="ghost" onclick={() => (current.values.voice = voice)}>{voice}</button>{/each}
            </div>
          {/if}
        {/each}
        {#if task.id === "speak"}
          <label class="check"><input type="checkbox" bind:checked={current.stream} /> Escuchar mientras se genera</label>
        {/if}
        <label>
          Puerto del servidor
          <input type="number" min="1" max="65535" placeholder={detected.length ? `automático (${detected[0].port})` : "automático"} bind:value={() => ports[task.modality] ?? null, (v) => (ports[task.modality] = v)} />
        </label>
      </fieldset>
      {#if current.error}<p class="error" role="alert">{current.error}</p>{/if}
      <div class="actions">
        {#if current.busy}
          <span class="hint" role="status">{current.busy}</span>
          {#if task.result === "live"}
            <button type="button" class="danger" onclick={() => stopListening(task)}>Detener</button>
          {:else}
            <button type="button" class="danger" onclick={() => cancel(task)}>Cancelar</button>
          {/if}
        {:else}
          <button type="submit" class="primary">{task.result === "live" ? "Empezar a escuchar" : group === "tools" ? "Ejecutar" : task.label}</button>
        {/if}
      </div>
    </form>
  {/key}
  </div>

  <div class="results" aria-live="polite">
  {#if !current.outputs.length && !current.text && !current.ranking.length && !current.similarity}
    <div class="blank">
      <span class={["badge-icon", { pulse: current.busy !== "" }]}><Icon name={group} /></span>
      <p>{current.busy || "Aquí aparecerá el resultado."}</p>
    </div>
  {/if}
  {#each current.outputs as item}
    <figure class="card">
      {#if item.type.startsWith("image/")}
        <img src="data:{item.type};base64,{item.data}" alt="Resultado" />
      {:else if item.type.startsWith("audio/")}
        <audio controls src="data:{item.type};base64,{item.data}"></audio>
      {:else if item.type.startsWith("video/")}
        <!-- svelte-ignore a11y_media_has_caption -->
        <video controls src="data:{item.type};base64,{item.data}"></video>
      {/if}
      <figcaption class="actions">
        <span class="hint">{item.saved ? `Guardado en ${item.saved}` : item.name}</span>
        <button type="button" onclick={() => save(item, current)}>Guardar en Descargas</button>
      </figcaption>
    </figure>
  {/each}

  {#if current.text}
    <div class="card">
      <pre class="result">{current.text}</pre>
      {#if current.segments.length > 0}
        <details>
          <summary>Con tiempos</summary>
          {#each current.segments as segment}
            <p><code>{segment.start.toFixed(1)}–{segment.end.toFixed(1)} s</code> {segment.speaker ? `${segment.speaker}: ` : ""}{segment.text}</p>
          {/each}
        </details>
      {/if}
      <div class="actions"><button type="button" onclick={() => navigator.clipboard.writeText(current.text)}>Copiar</button></div>
    </div>
  {/if}

  {#if current.ranking.length > 0}
    <ol class="card">
      {#each current.ranking as entry}<li><code>{entry.score.toFixed(3)}</code> {entry.document}</li>{/each}
    </ol>
  {/if}

  {#if current.similarity}
    <div class="card scroll">
      <h3>Similitud entre textos · {current.similarity.dimensions} dimensiones</h3>
      <table>
        <tbody>
          {#each current.similarity.rows as row, i}
            <tr>
              <th scope="row">{i + 1}. {current.similarity.texts[i]}</th>
              {#each row as value}<td>{value.toFixed(2)}</td>{/each}
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
  {/if}
  </div>
  </div>
</div>
