import { describe, expect, it } from "vitest";
import { emptyAnswer, userTurn } from "./chat";
import { chatTitle, encodeBase64, toMarkdown } from "./chats";
import { decodeText } from "./studio";

describe("saved conversations", () => {
  it("takes its title from the first question", () => {
    expect(chatTitle([userTurn("  Hola\nmundo")])).toBe("Hola");
    expect(chatTitle([userTurn("é".repeat(70))])).toBe(`${"é".repeat(60)}…`);
    expect(chatTitle([])).toBe("Conversación");
  });

  it("exports to Markdown, leaving out empty answers", () => {
    const answer = { ...emptyAnswer(), content: "**Sí**" };
    expect(toMarkdown([userTurn("¿Ya?"), answer, emptyAnswer()])).toBe("# ¿Ya?\n\n## Tú\n\n¿Ya?\n\n## Gufo\n\n**Sí**\n");
    expect(decodeText(encodeBase64("añ€"))).toBe("añ€");
  });
});
