import type { ChatEvent, Message } from "./api";

export interface Turn extends Message {
  reasoning: string;
  /** Why the answer is incomplete, shown under it. */
  note: string;
}

export const userTurn = (content: string): Turn => ({ role: "user", content, reasoning: "", note: "" });
export const emptyAnswer = (): Turn => ({ role: "assistant", content: "", reasoning: "", note: "" });

export function applyEvent(turn: Turn, event: ChatEvent): Turn {
  if (event.type === "delta") {
    return {
      ...turn,
      content: turn.content + event.content,
      reasoning: turn.reasoning + event.reasoning,
    };
  }
  const notes: Record<string, string> = {
    length: "Cortada: se alcanzó el límite de tokens.",
    cancelled: "Detenida.",
  };
  return { ...turn, note: notes[event.finishReason] ?? "" };
}

/** The messages to send: answers that never produced text are left out. */
export function history(turns: Turn[]): Message[] {
  return turns
    .filter((turn) => turn.role === "user" || turn.content !== "")
    .map(({ role, content }) => ({ role, content }));
}
