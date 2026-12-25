import { Channel, invoke } from "@tauri-apps/api/core";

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
  role: "user" | "assistant";
  content: string;
}

export type ChatEvent =
  | { type: "delta"; content: string; reasoning: string }
  | { type: "done"; finishReason: string };

export const connect = (profile: Profile) => invoke<Status>("connect", { profile });
export const disconnect = () => invoke<void>("disconnect");
export const getStatus = () => invoke<Status>("status");
export const cancelChat = (id: number) => invoke<void>("cancel_chat", { id });

export function chat(
  id: number,
  model: string,
  messages: Message[],
  onEvent: (event: ChatEvent) => void,
): Promise<void> {
  const channel = new Channel<ChatEvent>();
  channel.onmessage = onEvent;
  return invoke<void>("chat", { id, model, messages, onEvent: channel });
}

export type Target = { mode: "local" } | { mode: "ssh"; destination: string; sshPort: number | null };

export interface LaunchConfig {
  program: string;
  model: string;
  servedName: string;
  port: number;
  extraArgs: string;
}

export interface LogBatch {
  lines: string[];
  next: number;
  running: boolean;
  exit: string | null;
}

export const startServer = (target: Target, config: LaunchConfig) =>
  invoke<void>("start_server", { target, config });
export const stopServer = () => invoke<void>("stop_server");
export const serverLogs = (after: number) => invoke<LogBatch>("server_logs", { after });
