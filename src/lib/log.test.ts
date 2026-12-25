import { describe, expect, it } from "vitest";
import { appendBatch, emptyLog } from "./log";
import { parseSettings } from "./settings";

describe("appendBatch", () => {
  it("appends lines and moves the cursor", () => {
    let log = appendBatch(emptyLog, { lines: ["a"], next: 1, running: true, exit: null, ok: false });
    log = appendBatch(log, { lines: ["b"], next: 2, running: false, exit: "fin", ok: true });
    expect(log).toEqual({ lines: ["a", "b"], next: 2, running: false, exit: "fin", ok: true });
  });

  it("keeps only the last lines", () => {
    const lines = Array.from({ length: 2500 }, (_, i) => String(i));
    const log = appendBatch(emptyLog, { lines, next: 2500, running: true, exit: null, ok: false });
    expect(log.lines).toHaveLength(2000);
    expect(log.lines.at(-1)).toBe("2499");
  });
});

describe("parseSettings", () => {
  it("fills what is missing and survives garbage", () => {
    const saved = parseSettings('{"server":{"model":"qwen","program":"/opt/gufo"}}');
    expect(saved.servers.llm).toMatchObject({ model: "qwen", port: 8080 });
    // Where the previous version kept the path to gufo.
    expect(saved.engines.gufo.program).toBe("/opt/gufo");
    expect(parseSettings("{nope").connection.mode).toBe("local");
  });
});
