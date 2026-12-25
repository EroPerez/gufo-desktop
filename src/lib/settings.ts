import type { Backend, EngineKind, Profile, Target } from "./api";

const defaults = {
  connection: {
    mode: "local" as Profile["mode"],
    port: 8080,
    destination: "",
    sshPort: null as number | null,
    remotePort: 8080,
    baseUrl: "",
  },
  /** `gufo serve`, when the app runs it itself. */
  server: {
    model: "",
    servedName: "",
    port: 8080,
    context: "",
    sessions: null as number | null,
    logLevel: "",
    extraArgs: "",
  },
  /** Both engines are configured side by side and can be used at once. */
  engines: {
    gufo: { program: "gufo", modelsDir: "", extensionsDir: "" },
    strix: { program: "~/.strix-serve/bin/strix-serve" },
  },
  /** The engine whose models, extensions and server are on screen. */
  engine: "gufo" as EngineKind,
  stack: {
    model: "",
    context: "",
    halogen: false,
    force: false,
    modality: "llm",
    addModel: "",
    logs: "",
  },
  chat: {
    system: "",
    temperature: null as number | null,
    maxTokens: null as number | null,
    reasoningEffort: "",
  },
  theme: "system" as "system" | "light" | "dark",
};

export type Settings = typeof defaults;

const KEY = "gufo-desktop.settings";

export function parseSettings(stored: string | null): Settings {
  const settings = structuredClone(defaults);
  try {
    const saved = JSON.parse(stored ?? "{}");
    Object.assign(settings.connection, saved.connection);
    Object.assign(settings.server, saved.server);
    // Where the first version kept the path to gufo.
    if (saved.server?.program) settings.engines.gufo.program = saved.server.program;
    Object.assign(settings.engines.gufo, saved.engines?.gufo);
    Object.assign(settings.engines.strix, saved.engines?.strix);
    Object.assign(settings.stack, saved.stack);
    Object.assign(settings.chat, saved.chat);
    settings.engine = saved.engine ?? settings.engine;
    settings.theme = saved.theme ?? settings.theme;
  } catch {
    return structuredClone(defaults);
  }
  return settings;
}

export const loadSettings = () => parseSettings(localStorage.getItem(KEY));
export const saveSettings = (settings: Settings) => localStorage.setItem(KEY, JSON.stringify(settings));

export function backend(settings: Settings, kind: EngineKind): Backend {
  const { gufo, strix } = settings.engines;
  return kind === "gufo"
    ? { kind, ...gufo }
    : { kind, program: strix.program, modelsDir: "", extensionsDir: "" };
}

/** Where commands run: the machine the connection points at, if it can be managed. */
export function target({ connection }: Settings): Target | null {
  const { mode, destination, sshPort } = connection;
  if (mode === "local") return { mode };
  if (mode === "ssh" && destination) return { mode, destination, sshPort: sshPort || null };
  return null;
}

/** The `serve llm` options of the fields, followed by what was typed by hand. */
export function serveArguments({ context, sessions, logLevel, extraArgs }: Settings["server"]): string {
  return [
    context.trim() && `--context ${context.trim()}`,
    sessions && `--sessions ${sessions}`,
    logLevel && `--log-level ${logLevel}`,
    extraArgs.trim(),
  ]
    .filter(Boolean)
    .join(" ");
}
