/** Saved conversations. */
import { invoke } from "@tauri-apps/api/core";
import type { Turn } from "./chat";

export interface Summary {
  id: string;
  title: string;
  updated: number;
}

export interface Chat {
  title: string;
  turns: Turn[];
}

export const newChatId = () => crypto.randomUUID();
export const listChats = () => invoke<Summary[]>("list_chats");
export const loadChat = (id: string) => invoke<Chat>("load_chat", { id });
export const saveChat = (id: string, chat: Chat) => invoke<void>("save_chat", { id, chat });
export const deleteChat = (id: string) => invoke<void>("delete_chat", { id });

/** The first line of what was first asked. */
export function chatTitle(turns: Turn[]): string {
  const first = turns.find((turn) => turn.role === "user")?.content ?? "";
  const line = [...(first.trim().split("\n")[0] ?? "")];
  return line.length > 60 ? `${line.slice(0, 60).join("")}…` : line.join("") || "Conversación";
}

export function toMarkdown(turns: Turn[]): string {
  const parts = turns
    .filter((turn) => turn.content)
    .map((turn) => `## ${turn.role === "user" ? "Tú" : "Gufo"}\n\n${turn.content}`);
  return `# ${chatTitle(turns)}\n\n${parts.join("\n\n")}\n`;
}

export function encodeBase64(text: string): string {
  let binary = "";
  for (const byte of new TextEncoder().encode(text)) binary += String.fromCharCode(byte);
  return btoa(binary);
}
