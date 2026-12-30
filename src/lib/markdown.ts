import MarkdownIt from "markdown-it";

// Raw HTML stays text, so nothing a model writes can run. Images would be
// fetched from wherever it says, so they stay as links.
const markdown = new MarkdownIt({ html: false, linkify: true, breaks: true }).disable("image");

const extensions: Record<string, string> = {
  bash: "sh", c: "c", cpp: "cpp", csharp: "cs", css: "css", csv: "csv", diff: "diff", go: "go",
  html: "html", java: "java", javascript: "js", js: "js", json: "json", jsx: "jsx", kotlin: "kt",
  markdown: "md", md: "md", php: "php", powershell: "ps1", py: "py", python: "py", rb: "rb",
  ruby: "rb", rs: "rs", rust: "rs", sh: "sh", shell: "sh", sql: "sql", svelte: "svelte",
  svg: "svg", toml: "toml", ts: "ts", tsx: "tsx", typescript: "ts", xml: "xml", yaml: "yaml", yml: "yml",
};

/** The name to download a code block as. What follows the language, as in
 * «```python main.py», names the file when it looks like one. */
export function fileName(info: string): string {
  const [language = "", ...rest] = info.trim().split(/\s+/);
  const given = rest.join(" ").replace(/^(title|file|filename)=/i, "").replace(/^["']|["']$/g, "");
  const named = given.split(/[/\\]/).pop()!.replace(/[<>:"|?*\x00-\x1f]/g, "");
  if (/^[^.].*\.[A-Za-z0-9]{1,8}$/.test(named)) return named;
  const known = language.toLowerCase();
  return `gufo-codigo.${Object.hasOwn(extensions, known) ? extensions[known] : "txt"}`;
}

// Each fenced block gets a header to copy or download it. The buttons only
// carry what to do: the text is read from the block when pressed.
const fence = markdown.renderer.rules.fence!;
markdown.renderer.rules.fence = (tokens, index, options, env, self) => {
  const name = markdown.utils.escapeHtml(fileName(tokens[index].info));
  return `<div class="code-block"><div class="code-head"><span>${name}</span>`
    + `<button type="button" class="ghost" data-action="copy">Copiar</button>`
    + `<button type="button" class="ghost" data-action="save" data-name="${name}">Descargar</button>`
    + `</div>${fence(tokens, index, options, env, self)}</div>`;
};

export const renderMarkdown = (text: string) => markdown.render(text);

/** Whether a link may be opened in the system browser. */
export const isExternal = (href: string) => /^(https?|mailto):/i.test(href);
