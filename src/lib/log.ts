import type { LogBatch } from "./api";

const KEPT = 2000;

export interface ServerLog {
  lines: string[];
  next: number;
  running: boolean;
  exit: string | null;
  ok: boolean;
}

export const emptyLog: ServerLog = { lines: [], next: 0, running: false, exit: null, ok: false };

export function appendBatch(log: ServerLog, batch: LogBatch): ServerLog {
  // A lower cursor means there is no process any more: keep what is shown.
  const lines = batch.lines.length ? [...log.lines, ...batch.lines].slice(-KEPT) : log.lines;
  return { lines, next: Math.max(log.next, batch.next), running: batch.running, exit: batch.exit, ok: batch.ok };
}
