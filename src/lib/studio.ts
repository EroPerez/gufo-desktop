/** Every non-chat task of `gufo serve`, as data: what to ask, where to send it
 * and what comes back. */
import type { ApiRequest, Profile, Upload } from "./api";

export const modalities = [
  "llm", "asr", "tts", "audio-generation", "image", "video", "frame-postprocess",
  "embedding", "rerank", "decision", "object-generation",
] as const;
export type Modality = (typeof modalities)[number];

export const modalityNames: Record<Modality, string> = {
  llm: "Texto (chat)",
  asr: "Transcripción",
  tts: "Texto a voz",
  "audio-generation": "Música y efectos",
  image: "Imagen",
  video: "Video",
  "frame-postprocess": "Ampliar e interpolar",
  embedding: "Embeddings",
  rerank: "Reranking",
  decision: "Decisiones",
  "object-generation": "Objetos 3D",
};

/** What each extension serves, as its `extension.json` declares it. */
const byExtension: Record<string, Modality> = {
  deepseek41flash: "llm",
  inkling2: "llm",
  loom: "llm",
  nemochonk_nano: "llm",
  qwen: "llm",
  qwen38_flash_next: "llm",
  qwen4_35b_a3b: "llm",
  embedding_gemma2: "embedding",
  qwen3_reranker: "rerank",
  qwen3_asr: "asr",
  qwen3_tts: "tts",
  qwen_image_21: "image",
  minimax_h3: "video",
  yue2: "audio-generation",
  seamless_expressive: "asr",
};
/** Where one extension serves two things, the provider tells them apart. */
const byProvider: Record<string, Modality> = { "seamless-m4t-v2": "asr", "seamless-m4t-v2-tts": "tts" };
/** For a model the catalog does not list, such as a folder of weights. */
const byName: [RegExp, Modality][] = [
  [/embeddinggemma/, "embedding"],
  [/qwen3-reranker/, "rerank"],
  [/qwen3-asr/, "asr"],
  [/qwen3-tts/, "tts"],
  [/qwen-image/, "image"],
  [/minimax-h3/, "video"],
  [/yue2/, "audio-generation"],
  [/seamless-m4t-v2-tts/, "tts"],
  [/seamless-m4t-v2|seamless-expressive/, "asr"],
];

export const modalityOfExtension = (name: string): Modality | null => byExtension[name] ?? null;

/** The modality of a model, from its catalog entry or else its name; null when
 * neither tells, so the choice stays with whoever typed it. */
export function modalityOfModel(
  model: string,
  catalog: { id: string; extension: string; provider: string }[],
): Modality | null {
  const id = model.trim();
  const entry = catalog.find((m) => m.id === id);
  const known = entry && (byProvider[entry.provider] ?? byExtension[entry.extension]);
  if (known) return known;
  const name = id.split(/[/\\]/).filter(Boolean).pop()?.toLowerCase() ?? "";
  return byName.find(([pattern]) => pattern.test(name))?.[1] ?? null;
}

export type Group = "audio" | "image" | "video" | "tools";

export interface Field {
  name: string;
  label: string;
  kind: "text" | "area" | "lines" | "number" | "select" | "file";
  required?: boolean;
  placeholder?: string;
  options?: string[];
  accept?: string;
  multiple?: boolean;
  /** Groups the value in an object, as video does with `gufo.seed`. */
  under?: string;
  /** How a file travels in a JSON body; a data URL unless said otherwise. */
  base64?: boolean;
}

export type Result = "live" | "transcript" | "audio" | "images" | "job" | "embeddings" | "rerank" | "json";

export interface Task {
  id: string;
  group: Group;
  label: string;
  modality: Modality;
  path: string;
  /** Multipart always, or only when a file was chosen. */
  multipart?: "always" | "files";
  fields: Field[];
  result: Result;
  extra?: Record<string, string>;
}

const seed: Field = { name: "seed", label: "Semilla", kind: "number", placeholder: "al azar" };
const prompt: Field = { name: "prompt", label: "Descripción", kind: "area", required: true };
const scale: Field = { name: "scale", label: "Escala", kind: "number", placeholder: "la del modelo" };
const duration: Field = { name: "duration", label: "Duración (s)", kind: "number", placeholder: "la del modelo" };
const sizes = ["", "1024x1024", "1344x768", "768x1344", "2048x2048"];
const videoFile: Field = { name: "video", label: "Video", kind: "file", accept: "video/*", required: true };

export const tasks: Task[] = [
  {
    id: "transcribe", group: "audio", label: "Transcribir", modality: "asr",
    path: "/v1/audio/transcriptions", multipart: "always", result: "transcript",
    extra: { response_format: "verbose_json" },
    fields: [
      { name: "file", label: "Audio", kind: "file", accept: "audio/*,video/mp4,video/webm", required: true },
      { name: "language", label: "Idioma", kind: "text", placeholder: "automático" },
      { name: "prompt", label: "Contexto", kind: "text", placeholder: "nombres o términos que aparecen" },
    ],
  },
  {
    id: "live", group: "audio", label: "En vivo", modality: "asr",
    path: "/v1/realtime", result: "live",
    fields: [{ name: "language", label: "Idioma", kind: "text", placeholder: "automático" }],
  },
  {
    id: "speak", group: "audio", label: "Texto a voz", modality: "tts",
    path: "/v1/audio/speech", result: "audio", extra: { response_format: "wav" },
    fields: [
      { name: "input", label: "Texto", kind: "area", required: true },
      { name: "voice", label: "Voz", kind: "text", placeholder: "según el modelo" },
      { name: "language", label: "Idioma", kind: "text", placeholder: "automático" },
      { name: "instructions", label: "Cómo suena la voz (VoiceDesign)", kind: "text" },
      { name: "reference_audio", label: "Voz a clonar, WAV (Base)", kind: "file", accept: ".wav,audio/wav", base64: true },
      { name: "reference_text", label: "Lo que dice esa grabación", kind: "text" },
      seed,
    ],
  },
  {
    id: "music", group: "audio", label: "Música", modality: "audio-generation",
    path: "/v1/audio/music", result: "job",
    fields: [prompt, { name: "lyrics", label: "Letra", kind: "area" }, duration, seed],
  },
  {
    id: "sound", group: "audio", label: "Efectos de sonido", modality: "audio-generation",
    path: "/v1/audio/sound-effects", result: "job", fields: [prompt, duration, seed],
  },
  {
    id: "generate", group: "image", label: "Generar", modality: "image",
    path: "/v1/images/generations", result: "images",
    fields: [
      prompt,
      { name: "negative_prompt", label: "Evitar (con guía mayor que 1)", kind: "text" },
      { name: "size", label: "Tamaño", kind: "select", options: sizes },
      { name: "n", label: "Cantidad", kind: "number", placeholder: "1" },
      { name: "steps", label: "Pasos", kind: "number", placeholder: "40" },
      { name: "guidance_scale", label: "Guía", kind: "number", placeholder: "1" },
      seed,
    ],
  },
  {
    id: "edit", group: "image", label: "Editar", modality: "image",
    path: "/v1/images/edits", multipart: "always", result: "images",
    fields: [
      { name: "image[]", label: "Imágenes (PNG o JPEG)", kind: "file", accept: "image/png,image/jpeg", multiple: true, required: true },
      prompt,
      { name: "mask", label: "Máscara PNG (lo transparente se repinta)", kind: "file", accept: "image/png" },
      { name: "size", label: "Tamaño", kind: "select", options: sizes },
      { name: "steps", label: "Pasos", kind: "number", placeholder: "40" },
      seed,
    ],
  },
  {
    id: "upscale", group: "image", label: "Ampliar", modality: "frame-postprocess",
    path: "/v1/images/upscale", multipart: "always", result: "images",
    fields: [{ name: "image", label: "Imagen", kind: "file", accept: "image/*", required: true }, scale],
  },
  {
    id: "generate", group: "video", label: "Generar", modality: "video",
    path: "/v1/videos", multipart: "files", result: "job",
    fields: [
      prompt,
      { name: "size", label: "Tamaño", kind: "select", options: ["512x512", "1344x768"] },
      { name: "seconds", label: "Segundos", kind: "select", options: ["5", "1", "8", "10", "14"] },
      { name: "first_frame", label: "Primer fotograma", kind: "file", accept: "image/png,image/jpeg,image/webp" },
      { name: "last_frame", label: "Último fotograma", kind: "file", accept: "image/png,image/jpeg,image/webp" },
      { ...seed, under: "gufo" },
    ],
  },
  {
    id: "upscale", group: "video", label: "Ampliar", modality: "frame-postprocess",
    path: "/v1/videos/upscale", multipart: "always", result: "job", fields: [videoFile, scale],
  },
  {
    id: "interpolate", group: "video", label: "Interpolar", modality: "frame-postprocess",
    path: "/v1/videos/interpolate", multipart: "always", result: "job",
    fields: [videoFile, { name: "multiplier", label: "Multiplicar fotogramas", kind: "number", required: true, placeholder: "2" }],
  },
  {
    id: "embeddings", group: "tools", label: "Embeddings", modality: "embedding",
    path: "/v1/embeddings", result: "embeddings",
    fields: [{ name: "input", label: "Textos, uno por línea", kind: "lines", required: true }],
  },
  {
    id: "rerank", group: "tools", label: "Reranking", modality: "rerank",
    path: "/v1/rerank", result: "rerank",
    fields: [
      { name: "query", label: "Consulta", kind: "text", required: true },
      { name: "documents", label: "Documentos, uno por línea", kind: "lines", required: true },
      { name: "top_n", label: "Cuántos devolver", kind: "number", placeholder: "todos" },
    ],
  },
  {
    id: "decision", group: "tools", label: "Decisiones", modality: "decision",
    path: "/v1/systemone", result: "json",
    fields: [{ name: "body", label: "Petición en JSON, con la forma que pida el modelo", kind: "area", required: true }],
  },
  {
    id: "object", group: "tools", label: "Objetos 3D", modality: "object-generation",
    path: "/v1/3d/generations", result: "job",
    fields: [{ ...prompt, required: false }, { name: "image", label: "Imagen", kind: "file", accept: "image/*" }, seed],
  },
];

export const groupTasks = (group: Group) => tasks.filter((task) => task.group === group);

export type Values = Record<string, string | number | null | undefined>;
export type Files = Record<string, Upload[]>;

/** The text of each utterance, in the order they began. */
export interface Utterance {
  item: string;
  text: string;
}

export function hear(heard: Utterance[], event: { type: "delta" | "text"; item: string; text: string }): Utterance[] {
  const at = heard.findIndex((u) => u.item === event.item);
  if (at < 0) return [...heard, { item: event.item, text: event.text }];
  const text = event.type === "delta" ? heard[at].text + event.text : event.text;
  return heard.map((u, i) => (i === at ? { item: event.item, text } : u));
}

export const transcriptOf = (heard: Utterance[]) =>
  heard.map((u) => u.text.trim()).filter(Boolean).join("\n");

const lines = (text: string) => text.split("\n").map((line) => line.trim()).filter(Boolean);

/** The call a task makes with what was filled in. `model` is what the server
 * says it serves. */
export function buildRequest(task: Task, values: Values, files: Files, model: string): ApiRequest {
  if (task.result === "json") {
    let json: unknown;
    try {
      json = JSON.parse(String(values.body ?? ""));
    } catch (cause) {
      throw new Error(`El JSON no es válido: ${(cause as Error).message}`);
    }
    return { method: "POST", path: task.path, json };
  }

  const body: Record<string, unknown> = { ...(model && { model }), ...task.extra };
  const uploads: Upload[] = [];
  for (const field of task.fields) {
    if (field.kind === "file") {
      const chosen = files[field.name] ?? [];
      if (field.required && chosen.length === 0) throw new Error(`Falta «${field.label}»`);
      uploads.push(...chosen.map((file) => ({ ...file, field: field.name })));
      continue;
    }
    const raw = values[field.name] ?? (field.kind === "select" ? field.options?.[0] : "");
    const text = String(raw ?? "").trim();
    if (!text) {
      if (field.required) throw new Error(`Falta «${field.label}»`);
      continue;
    }
    const value = field.kind === "number" ? Number(text) : field.kind === "lines" ? lines(text) : text;
    if (field.under) body[field.under] = { ...(body[field.under] as object), [field.name]: value };
    else body[field.name] = value;
  }

  const multipart = task.multipart === "always" || (task.multipart === "files" && uploads.length > 0);
  if (multipart) {
    const fields = Object.entries(body).map(
      ([name, value]): [string, string] => [name, typeof value === "object" ? JSON.stringify(value) : String(value)],
    );
    return { method: "POST", path: task.path, fields, files: uploads };
  }
  for (const file of uploads) {
    const base64 = task.fields.find((f) => f.name === file.field)?.base64;
    body[file.field] = base64 ? file.data : `data:${file.mime || "application/octet-stream"};base64,${file.data}`;
  }
  return { method: "POST", path: task.path, json: body };
}

/** A gufo server that answered on a port. */
export interface Found {
  port: number;
  modality: string;
  model: string;
}

/** The port to reach a modality on: the one typed by hand unless other servers
 * show it is stale, else wherever it was found, the connection first. Null is
 * the connected server. */
export function portFor(
  modality: Modality,
  typed: number | null | undefined,
  found: Found[],
  connected: number | null,
): number | null {
  const serving = found.filter((f) => f.modality === modality).map((f) => f.port);
  if (typed && (serving.includes(typed) || serving.length === 0)) return typed;
  if (connected && serving.includes(connected)) return null;
  return serving[0] ?? null;
}

/** gufo's answer when the server asked does not have the service, explained. */
export function explain(error: string, modality: Modality): string {
  if (!/is not configured|no admite \/v1\/realtime/.test(error)) return error;
  return `Ese servidor no hace «${modalityNames[modality]}». Arranca uno de esa modalidad (en Servidor o con strix-serve) y la app lo detectará.`;
}

/** The connection to use for a modality served on its own port, or null for
 * the connected server. */
export function profileFor(profile: Profile, port: number | null | undefined): Profile | null {
  if (!port) return null;
  if (profile.mode === "local") return { mode: "local", port };
  if (profile.mode === "ssh") return { ...profile, remotePort: port };
  const url = new URL(profile.baseUrl.trim());
  url.port = String(port);
  return { mode: "url", baseUrl: url.toString() };
}

export function decodeText(base64: string): string {
  return new TextDecoder().decode(Uint8Array.from(atob(base64), (c) => c.charCodeAt(0)));
}

export const decodeJson = (base64: string) => JSON.parse(decodeText(base64));

export interface Segment {
  start: number;
  end: number;
  text: string;
  speaker?: string;
}

/** A transcription answer: the verbose JSON, or plain text. */
export function parseTranscript(body: string): { text: string; segments: Segment[] } {
  try {
    const parsed = JSON.parse(body);
    if (typeof parsed?.text === "string") return { text: parsed.text, segments: parsed.segments ?? [] };
  } catch {
    // Plain text.
  }
  return { text: body, segments: [] };
}

export function cosine(a: number[], b: number[]): number {
  let dot = 0, na = 0, nb = 0;
  for (let i = 0; i < a.length; i++) {
    dot += a[i] * b[i];
    na += a[i] * a[i];
    nb += b[i] * b[i];
  }
  return dot / (Math.sqrt(na * nb) || 1);
}

const extensions: Record<string, string> = {
  "audio/wav": "wav", "audio/x-wav": "wav", "video/mp4": "mp4", "image/png": "png",
  "image/jpeg": "jpg", "model/gltf-binary": "glb", "application/json": "json", "text/plain": "txt",
};

export const mimeType = (contentType: string) => contentType.split(";")[0].trim().toLowerCase();
export const extension = (contentType: string) => extensions[mimeType(contentType)] ?? "bin";
