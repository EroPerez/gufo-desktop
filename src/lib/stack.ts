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
}

export function services(state: StackState, host: string | null): Service[] {
  const web = (id: string, label: string, container: string, port: number | null, path = "") => {
    const up = state.up.has(container);
    return { id, label, up, url: up && host && port ? `http://${host}:${port}${path}` : "" };
  };
  return [
    web("chat", "Chat (Open WebUI)", "stack-webui", 3000),
    web("litellm", "LiteLLM", "stack-litellm", 4000, "/ui"),
    web("db", "Base de datos", "stack-db", null),
    ...state.models.map((m) => ({
      id: m.name,
      label: `API de ${m.name}`,
      up: m.active,
      url: m.active && host ? m.url.replace("127.0.0.1", host) : "",
    })),
    ...(state.up.has("stack-tunnel")
      ? [{ id: "tunnel", label: "Túnel", up: true, url: state.tunnel }]
      : []),
  ];
}
