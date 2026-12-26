import { describe, expect, it } from "vitest";
import { instanceOf, parseStack, services, stackHost } from "./stack";

const output = `Motor: gufo | puerto 8080 | API http://127.0.0.1:8080/v1
Componentes: litellm on | chat on | db off | tunnel off
NAMES         STATUS        PORTS
stack-gufo    Up 2 hours    127.0.0.1:8080->8080/tcp
stack-webui   Up 2 hours    127.0.0.1:3000->8080/tcp
stack-db      Exited (1)

MODELO                       ESTADO    CONTEXTO  LOCAL                    RED LOCAL
qwen4                        activo    128k      http://127.0.0.1:8080/v1 apagada
gufo/qwen3-asr-asr           failed    -         http://127.0.0.1:8081/v1 apagada
`;

describe("parseStack", () => {
  it("lists what is really up, with links", () => {
    const state = parseStack(output);
    expect(state.lan).toBe(false);
    expect(services(state, "127.0.0.1").map((s) => [s.id, s.up, s.url])).toEqual([
      ["chat", true, "http://127.0.0.1:3000"],
      ["litellm", false, ""],
      ["db", false, ""],
      ["qwen4", true, "http://127.0.0.1:8080/v1"],
      ["gufo/qwen3-asr-asr", false, ""],
    ]);
  });
  it("says how to stop each service", () => {
    const stops = services(parseStack(output + "gufo/voz-tts  activo  -  http://127.0.0.1:8082/v1 apagada"), null).map(
      (s) => s.stop?.action,
    );
    expect(stops).toEqual([
      { type: "switch", setting: "chat", on: false },
      undefined,
      undefined,
      { type: "down" },
      { type: "remove", modality: "asr", model: "qwen3-asr" },
      { type: "remove", modality: "tts", model: "voz" },
    ]);
    expect(instanceOf("gufo/qwen4")).toEqual({ modality: "llm", model: "qwen4" });
  });
  it("links to another machine only when its ports are open", () => {
    expect(parseStack("stack-webui  Up 1s  0.0.0.0:3000->8080/tcp").lan).toBe(true);
    expect(stackHost("me@box", true)).toBe("box");
    expect(stackHost("me@box", false)).toBeNull();
  });
});
