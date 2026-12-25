import type { Profile } from "./api";

const defaults = {
  connection: {
    mode: "local" as Profile["mode"],
    port: 8080,
    destination: "",
    sshPort: null as number | null,
    remotePort: 8080,
    baseUrl: "",
  },
  server: {
    program: "gufo",
    model: "",
    servedName: "",
    port: 8080,
    extraArgs: "",
  },
};

export type Settings = typeof defaults;

const KEY = "gufo-desktop.settings";

export function parseSettings(stored: string | null): Settings {
  try {
    const saved = JSON.parse(stored ?? "{}");
    return {
      connection: { ...defaults.connection, ...saved.connection },
      server: { ...defaults.server, ...saved.server },
    };
  } catch {
    return structuredClone(defaults);
  }
}

export const loadSettings = () => parseSettings(localStorage.getItem(KEY));
export const saveSettings = (settings: Settings) => localStorage.setItem(KEY, JSON.stringify(settings));
