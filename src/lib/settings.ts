import type { Backend, EngineKind, Profile, Runtime, Target } from "./api";
import { modalities, type Modality } from "./studio";

const serverForm = (port: number) => ({
  model: "",
  servedName: "",
  port,
  context: "",
  sessions: null as number | null,
  logLevel: "",
  extraArgs: "",
});
export type ServerForm = ReturnType<typeof serverForm>;

/** Each modality gets its own port, so that several can run at once. */
const serverForms = () =>
  Object.fromEntries(
    modalities.map((modality, i) => [modality, serverForm(i === 0 ? 8080 : 8090 + i)]),
  ) as Record<Modality, ServerForm>;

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
  servers: serverForms(),
  modality: "llm" as Modality,
  /** The port of each modality served apart from the connection. */
  ports: {} as Partial<Record<Modality, number | null>>,
  /** Both engines are configured side by side and can be used at once. */
  engines: {
    gufo: { program: "gufo", modelsDir: "", extensionsDir: "", runtime: "native" as Runtime, image: "" },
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
    // Where earlier versions kept the only server.
    const { program, ...llm } = saved.server ?? {};
    Object.assign(settings.servers.llm, llm);
    for (const modality of modalities) Object.assign(settings.servers[modality], saved.servers?.[modality]);
    if (modalities.includes(saved.modality)) settings.modality = saved.modality;
    Object.assign(settings.ports, saved.ports);
    // Where the first version kept the path to gufo.
    if (program) settings.engines.gufo.program = program;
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
  // Containers are only run on this machine.
  const runtime = settings.connection.mode === "local" ? gufo.runtime : "native";
  return kind === "gufo"
    ? { kind, ...gufo, runtime }
    : { kind, program: strix.program, modelsDir: "", extensionsDir: "", runtime: "native", image: "" };
}

/** Where commands run: the machine the connection points at, if it can be managed. */
export function target({ connection }: Settings): Target | null {
  const { mode, destination, sshPort } = connection;
  if (mode === "local") return { mode };
  if (mode === "ssh" && destination) return { mode, destination, sshPort: sshPort || null };
  return null;
}

/** The options of the fields, followed by what was typed by hand. Only text
 * models take a context and sessions from them. */
export function serveArguments(modality: Modality, form: ServerForm): string {
  const { context, sessions, logLevel, extraArgs } = form;
  return [
    modality === "llm" && context.trim() && `--context ${context.trim()}`,
    modality === "llm" && sessions && `--sessions ${sessions}`,
    logLevel && `--log-level ${logLevel}`,
    extraArgs.trim(),
  ]
    .filter(Boolean)
    .join(" ");
}
