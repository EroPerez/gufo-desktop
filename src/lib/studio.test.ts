import { describe, expect, it } from "vitest";
import { hear, transcriptOf, buildRequest, cosine, decodeJson, extension, modalities, modalityOfExtension, modalityOfModel, parseTranscript, profileFor, tasks, type Group, portFor } from "./studio";

const task = (group: Group, id: string) => tasks.find((t) => t.group === group && t.id === id)!;
const wav = { field: "", name: "a.wav", mime: "audio/wav", data: "aGk=" };

describe("tasks", () => {
  it("covers every modality but chat", () => {
    expect(new Set(tasks.map((t) => t.modality))).toEqual(new Set(modalities.filter((m) => m !== "llm")));
  });

  it("sends JSON with only what was filled in", () => {
    const request = buildRequest(task("image", "generate"), { prompt: " un búho ", n: 2, seed: null }, {}, "qwen-image");
    expect(request.json).toEqual({ model: "qwen-image", prompt: "un búho", n: 2 });
  });

  it("splits lines", () => {
    const request = buildRequest(task("tools", "rerank"), { query: "q", documents: "a\n\n b \n" }, {}, "");
    expect(request.json).toEqual({ query: "q", documents: ["a", "b"] });
  });

  it("sends files as multipart", () => {
    const request = buildRequest(task("audio", "transcribe"), {}, { file: [wav] }, "asr");
    expect(request.fields).toContainEqual(["response_format", "verbose_json"]);
    expect(request.files).toEqual([{ ...wav, field: "file" }]);
  });

  it("switches video to multipart only with keyframes", () => {
    const video = task("video", "generate");
    const plain = buildRequest(video, { prompt: "p", seed: 7 }, {}, "h3");
    expect(plain.json).toEqual({ model: "h3", prompt: "p", size: "512x512", seconds: "5", gufo: { seed: 7 } });
    const framed = buildRequest(video, { prompt: "p", seed: 7 }, { first_frame: [wav] }, "h3");
    expect(framed.fields).toContainEqual(["gufo", '{"seed":7}']);
  });

  it("puts a voice to clone as plain base64", () => {
    const request = buildRequest(task("audio", "speak"), { input: "hola" }, { reference_audio: [wav] }, "tts");
    expect((request.json as Record<string, string>).reference_audio).toBe("aGk=");
  });

  it("asks for what is required", () => {
    expect(() => buildRequest(task("audio", "transcribe"), {}, {}, "")).toThrow("Audio");
    expect(() => buildRequest(task("audio", "speak"), {}, {}, "")).toThrow("Texto");
    expect(() => buildRequest(task("tools", "decision"), { body: "{" }, {}, "")).toThrow("JSON");
  });
});

describe("helpers", () => {
  it("points at another port", () => {
    expect(profileFor({ mode: "local", port: 8080 }, null)).toBeNull();
    expect(profileFor({ mode: "url", baseUrl: "http://box:8080" }, 8091)).toEqual({ mode: "url", baseUrl: "http://box:8091/" });
  });

  it("knows what a model is for", () => {
    const catalog = [
      { id: "voz", extension: "qwen3_tts", provider: "qwen3-tts" },
      { id: "s", extension: "seamless_m4t_v2", provider: "seamless-m4t-v2-tts" },
      { id: "chat", extension: "qwen", provider: "qwen27-q4" },
    ];
    expect(modalityOfModel("voz", catalog)).toBe("tts");
    expect(modalityOfModel("s", catalog)).toBe("tts");
    expect(modalityOfModel("chat", catalog)).toBe("llm");
    expect(modalityOfModel("/models/Qwen3-ASR-1.7B/", catalog)).toBe("asr");
    expect(modalityOfModel("C:\\m\\MiniMax-H3", [])).toBe("video");
    expect(modalityOfModel("mi-modelo.gguf", catalog)).toBeNull();
    expect(modalityOfExtension("yue2")).toBe("audio-generation");
  });

  it("reads a transcript as JSON or text", () => {
    expect(parseTranscript('{"text":"hola"}')).toEqual({ text: "hola", segments: [] });
    expect(parseTranscript("hola")).toEqual({ text: "hola", segments: [] });
  });

  it("reads bodies", () => {
    expect(decodeJson(btoa(String.fromCharCode(...new TextEncoder().encode('{"a":"é"}'))))).toEqual({ a: "é" });
    expect(extension("audio/wav; rate=24000")).toBe("wav");
    expect(cosine([1, 0], [1, 0])).toBe(1);
  });
});

describe("live transcription", () => {
  it("adds words to their utterance and keeps the final text", () => {
    let heard = hear([], { type: "delta", item: "a", text: "ho" });
    heard = hear(heard, { type: "delta", item: "a", text: "la" });
    heard = hear(heard, { type: "delta", item: "b", text: "adi" });
    expect(transcriptOf(heard)).toBe("hola\nadi");
    heard = hear(heard, { type: "text", item: "a", text: "Hola." });
    expect(transcriptOf(heard)).toBe("Hola.\nadi");
  });
});

describe("portFor", () => {
  const found = [{ port: 8081, modality: "asr", model: "a" }, { port: 8080, modality: "llm", model: "l" }];
  it("follows the server detected", () => {
    expect(portFor("asr", null, found, 8080)).toBe(8081);
    expect(portFor("llm", null, found, 8080)).toBeNull();
    expect(portFor("tts", null, found, 8080)).toBeNull();
  });
  it("keeps a typed port unless it is stale", () => {
    expect(portFor("asr", 8091, found, 8080)).toBe(8081);
    expect(portFor("tts", 9000, found, 8080)).toBe(9000);
  });
});
