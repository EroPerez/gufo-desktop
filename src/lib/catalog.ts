/** What `gufo model list --json` and `gufo extension list --json` print. */

export interface CatalogModel {
  id: string;
  extension: string;
  /** Which of the extension's providers runs it. */
  provider: string;
  description: string;
  status: string;
  downloadable: boolean;
  license: string;
  bytes: number;
}

export interface Extension {
  name: string;
  version: string;
  description: string;
  builtin: boolean;
  installed: boolean;
  status: string;
  newest: string;
  reason: string;
}

/** The report may follow other output, such as strix-serve's or a warning. */
function report(output: string): Record<string, unknown> {
  const start = output.indexOf("{");
  if (start < 0) throw new Error("La respuesta no es la lista esperada");
  return JSON.parse(output.slice(start, output.lastIndexOf("}") + 1));
}

const text = (value: unknown) => (typeof value === "string" ? value : "");

function entries(output: string, key: string): Record<string, unknown>[] {
  const list = report(output)[key];
  if (!Array.isArray(list)) throw new Error("La respuesta no es la lista esperada");
  return list;
}

export function parseModels(output: string): CatalogModel[] {
  return entries(output, "models").map((model) => ({
    id: text(model.id),
    extension: text(model.extension),
    provider: text(model.provider),
    description: text(model.description),
    status: text(model.status),
    downloadable: model.downloadable === true,
    license: text(model.license),
    bytes: typeof model.defaultBytes === "number" ? model.defaultBytes : 0,
  }));
}

export function parseExtensions(output: string): Extension[] {
  return entries(output, "extensions").map((extension) => ({
    name: text(extension.name),
    version: text(extension.version),
    description: text(extension.description),
    builtin: extension.builtin === true,
    installed: extension.installed === true,
    status: text(extension.status),
    newest: text(extension.newest),
    reason: text(extension.reason),
  }));
}

export const isInstalled = (model: CatalogModel) =>
  model.status.startsWith("installed") || model.status === "update available";

export function size(bytes: number): string {
  if (!bytes) return "";
  return bytes >= 1e9 ? `${(bytes / 1e9).toFixed(1)} GB` : `${Math.round(bytes / 1e6)} MB`;
}

/** A source gufo builds without review: a folder or a Git URL. */
export const isUnreviewed = (source: string) => /[/\\:]/.test(source) || source.startsWith(".");
