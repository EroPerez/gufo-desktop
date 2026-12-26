import { Channel, invoke } from "@tauri-apps/api/core";
import type { Found } from "./studio";

export type Profile =
  | { mode: "local"; port: number }
  | { mode: "ssh"; destination: string; sshPort: number | null; remotePort: number }
  | { mode: "url"; baseUrl: string };

export type Status =
  | { state: "ready"; models: Model[] }
  | { state: "loading"; progress: number; message: string }
  | { state: "offline"; message: string };

export interface Model {
  id: string;
  contextLength: number | null;
}

export interface Message {
  role: "system" | "user" | "assistant";
  content: string;
}

export type ChatEvent =
  | { type: "delta"; content: string; reasoning: string }
  | { type: "done"; finishReason: string };

export const connect = (profile: Profile) => invoke<Status>("connect", { profile });
export const disconnect = () => invoke<void>("disconnect");
export const getStatus = () => invoke<Status>("status");
export const openLink = (url: string) => invoke<void>("open_link", { url });
export const discoverServers = (profile: Profile, ports: number[]) =>
  invoke<Found[]>("discover_servers", { profile, ports });
export const cancelChat = (id: number) => invoke<void>("cancel_chat", { id });

export function chat(
  id: number,
  model: string,
  messages: Message[],
  options: ChatOptions,
  onEvent: (event: ChatEvent) => void,
): Promise<void> {
  const channel = new Channel<ChatEvent>();
  channel.onmessage = onEvent;
  return invoke<void>("chat", { id, model, messages, options, onEvent: channel });
}

export type Target = { mode: "local" } | { mode: "ssh"; destination: string; sshPort: number | null };

/** How `gufo` runs: installed, or in its image. */
export type Runtime = "native" | "podman" | "docker";

export interface LaunchConfig {
  runtime: Runtime;
  image: string;
  modality: string;
  program: string;
  model: string;
  servedName: string;
  port: number;
  extraArgs: string;
  modelsDir: string;
  extensionsDir: string;
}

export interface LogBatch {
  lines: string[];
  next: number;
  running: boolean;
  exit: string | null;
  ok: boolean;
}

export const startServer = (target: Target, config: LaunchConfig) =>
  invoke<void>("start_server", { target, config });
export const stopServer = (modality: string) => invoke<void>("stop_server", { modality });
/** Stops a server the app has no process of. */
export const stopExternal = (target: Target, port: number) => invoke<void>("stop_external", { target, port });
export const serverLogs = (modality: string, after: number) =>
  invoke<LogBatch>("server_logs", { modality, after });
export const runningServers = () => invoke<string[]>("running_servers");

export interface Upload {
  field: string;
  name: string;
  mime: string;
  /** Base64. */
  data: string;
}

export interface ApiRequest {
  method: "GET" | "POST" | "DELETE";
  path: string;
  json?: unknown;
  fields?: [string, string][];
  files?: Upload[];
}

export interface ApiResponse {
  contentType: string;
  /** Base64. */
  body: string;
}

/** Calls the connected server, or the one of `profile`. `cancelChat(id)` stops it. */
export const apiRequest = (id: number, profile: Profile | null, request: ApiRequest) =>
  invoke<ApiResponse>("api_request", { id, profile, request });
export const saveFile = (name: string, data: string) => invoke<string>("save_file", { name, data });

export interface ChatOptions {
  temperature: number | null;
  maxTokens: number | null;
  reasoningEffort: string | null;
}

export type EngineKind = "gufo" | "strix";

export interface Backend {
  kind: EngineKind;
  program: string;
  modelsDir: string;
  extensionsDir: string;
  runtime: Runtime;
  image: string;
}

export type Action =
  | { type: "modelInstall" | "modelRemove" | "modelVerify"; id: string }
  | { type: "modelUpdate" | "extensionUpdate" | "diagnose" | "update" | "down" }
  | { type: "extensionInstall"; source: string; confirmed: boolean }
  | { type: "extensionRemove"; name: string }
  | { type: "up"; model: string; context: string; halogen: boolean; force: boolean }
  | { type: "add"; modality: string; model: string; context: string }
  | { type: "remove"; modality: string; model: string }
  | { type: "stackLogs"; name: string }
  | { type: "runtime"; runtime: "podman" | "docker" }
  | { type: "stack"; command: "status" | "ps" | "metrics" | "update" | "profiles" }
  | { type: "switch"; setting: "chat" | "lan" | "autostart" | "litellm" | "webui" | "db"; on: boolean };

export const list = (target: Target, backend: Backend, listing: "models" | "extensions" | "version" | "runtime" | "status") =>
  invoke<string>("list", { target, backend, listing });
export const runAction = (target: Target, backend: Backend, action: Action) =>
  invoke<void>("run_action", { target, backend, action });
export const cancelAction = (kind: EngineKind) => invoke<void>("cancel_action", { kind });
export const actionLogs = (kind: EngineKind, after: number) =>
  invoke<LogBatch>("action_logs", { kind, after });

export type LiveEvent =
  | { type: "listening" }
  | { type: "delta" | "text"; item: string; text: string };

/** Transcribes the microphone. `cancelChat(id)` ends the recording. */
export function transcribeLive(
  id: number,
  profile: Profile | null,
  language: string,
  onEvent: (event: LiveEvent) => void,
): Promise<void> {
  const channel = new Channel<LiveEvent>();
  channel.onmessage = onEvent;
  return invoke<void>("transcribe_live", { id, profile, language, onEvent: channel });
}

export type SpeechEvent = { type: "playing" } | { type: "interrupted"; message: string };

/** Plays speech while it is generated; resolves with the whole of it. */
export function speakLive(
  id: number,
  profile: Profile | null,
  request: unknown,
  onEvent: (event: SpeechEvent) => void,
): Promise<ApiResponse> {
  const channel = new Channel<SpeechEvent>();
  channel.onmessage = onEvent;
  return invoke<ApiResponse>("speak_live", { id, profile, request, onEvent: channel });
}

export type ConfigFile = "gufo" | "halogen" | "profiles";
export const readConfig = (target: Target, file: ConfigFile) => invoke<string>("read_config", { target, file });
/** False if the file no longer holds `expected`; null overwrites whatever is there. */
export const writeConfig = (target: Target, file: ConfigFile, content: string, expected: string | null) =>
  invoke<boolean>("write_config", { target, file, content, expected });
