import type { Action } from "./api";
import { modalities, type Modality } from "./studio";

/** What `strix-serve status` says is really running. */
export interface StackState {
  models: { name: string; active: boolean; url: string }[];
  /** Containers that are up: stack-webui, stack-litellm… */
  up: Set<string>;
  /** Whether any published port is open beyond this machine. */
  lan: boolean;
  tunnel: string;
}

export function parseStack(output: string): StackState {
  const state: StackState = { models: [], up: new Set(), lan: false, tunnel: "" };
  let listed = false; // the models come after their header
  for (const line of output.split("\n")) {
    const model = listed && line.match(/^(\S+)\s+(\S+)\s.*?(http:\/\/127\.0\.0\.1:\d+\/v1)/);
    const container = line.match(/^(stack-[\w.-]+)\s+(Up\b.*)/);
    if (container) {
      state.up.add(container[1]);
      // A published port reads «127.0.0.1:3000->8080/tcp».
      const hosts = [...container[2].matchAll(/([\d.]+|\[?::\]?):\d+(-\d+)?->/g)];
      if (hosts.some((h) => h[1] !== "127.0.0.1")) state.lan = true;
    } else if (model) {
      state.models.push({ name: model[1], active: model[2] === "activo", url: model[3] });
    } else if (line.startsWith("MODELO ")) {
      listed = true;
    } else if (line.startsWith("URL del tunel: http")) {
      state.tunnel = line.slice("URL del tunel: ".length).trim();
    }
  }
  return state;
}

/** Where a port of the stack can be opened from here: this machine, or the
 * other one by name when its ports are open to the network. */
export function stackHost(destination: string | null, lan: boolean): string | null {
  if (destination === null) return "127.0.0.1";
  return lan ? destination.slice(destination.indexOf("@") + 1) : null;
}

export interface Service {
  id: string;
  label: string;
  up: boolean;
  /** Empty when it cannot be opened from here or is not a page. */
  url: string;
  /** How to stop it, when strix-serve can. */
  stop: { action: Action; label: string } | null;
}

/** The model and modality of an additional instance: `gufo/<id>` is a chat
 * one, the others are `gufo/<id>-<modality>`. */
export function instanceOf(name: string): { model: string; modality: Modality } {
  const id = name.replace(/^gufo\//, "");
  const modality = modalities.find((m) => m !== "llm" && id.endsWith(`-${m}`));
  return modality ? { model: id.slice(0, -modality.length - 1), modality } : { model: id, modality: "llm" };
}

export function services(state: StackState, host: string | null): Service[] {
  const web = (id: "chat" | "litellm" | "db", label: string, container: string, port: number | null, path = ""): Service => {
    const up = state.up.has(container);
    const action: Action = { type: "switch", setting: id, on: false };
    return { id, label, up, url: up && host && port ? `http://${host}:${port}${path}` : "", stop: up ? { action, label: "Apagar" } : null };
  };
  return [
    web("chat", "Chat (Open WebUI)", "stack-webui", 3000),
    web("litellm", "LiteLLM", "stack-litellm", 4000, "/ui"),
    web("db", "Base de datos", "stack-db", null),
    // The first model is the main one, which only goes down with the stack.
    ...state.models.map((m, i): Service => {
      const { model, modality } = instanceOf(m.name);
      return {
        id: m.name,
        label: `API de ${m.name}`,
        up: m.active,
        url: m.active && host ? m.url.replace("127.0.0.1", host) : "",
        stop:
          i > 0
            ? { action: { type: "remove", modality, model }, label: m.active ? "Detener" : "Quitar" }
            : m.active
              ? { action: { type: "down" }, label: "Detener todo" }
              : null,
      };
    }),
    ...(state.up.has("stack-tunnel")
      ? [{ id: "tunnel", label: "Túnel", up: true, url: state.tunnel, stop: null }]
      : []),
  ];
}
