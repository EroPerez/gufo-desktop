import { describe, expect, it } from "vitest";
import { applyEvent, emptyAnswer, history, userTurn } from "./chat";

describe("applyEvent", () => {
  it("appends content and reasoning", () => {
    let turn = emptyAnswer();
    turn = applyEvent(turn, { type: "delta", content: "Ho", reasoning: "mm" });
    turn = applyEvent(turn, { type: "delta", content: "la", reasoning: "" });
    expect(turn).toMatchObject({ content: "Hola", reasoning: "mm", note: "" });
  });

  it("notes a cut or stopped answer", () => {
    expect(applyEvent(emptyAnswer(), { type: "done", finishReason: "length" }).note).not.toBe("");
    expect(applyEvent(emptyAnswer(), { type: "done", finishReason: "cancelled" }).note).toBe("Detenida.");
    expect(applyEvent(emptyAnswer(), { type: "done", finishReason: "stop" }).note).toBe("");
  });
});

describe("history", () => {
  it("drops empty answers", () => {
    expect(history([userTurn("a"), emptyAnswer(), userTurn("b")])).toEqual([
      { role: "user", content: "a" },
      { role: "user", content: "b" },
    ]);
  });
});
