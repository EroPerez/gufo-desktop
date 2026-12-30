import { describe, expect, it } from "vitest";
import { fileName, isExternal, renderMarkdown } from "./markdown";

describe("renderMarkdown", () => {
  it("renders code, lists and tables", () => {
    expect(renderMarkdown("```js\na < b\n```")).toContain('<code class="language-js">a &lt; b');
    expect(renderMarkdown("- uno\n- dos")).toContain("<li>dos</li>");
    expect(renderMarkdown("a|b\n-|-\n1|2")).toContain("<td>2</td>");
  });

  it("never lets an answer add HTML, scripts or remote images", () => {
    const html = renderMarkdown('<img src=x onerror=alert(1)> [x](javascript:alert(1)) ![y](http://e/y.png)');
    expect(html).not.toContain("<img");
    expect(html).not.toContain('href="javascript');
  });

  it("opens only web and mail links", () => {
    expect(isExternal("https://example.com")).toBe(true);
    expect(isExternal("mailto:a@b.c")).toBe(true);
    expect(isExternal("file:///etc/passwd")).toBe(false);
    expect(isExternal("#seccion")).toBe(false);
  });
});

describe("downloading a code block", () => {
  it("names the file from the language, or from the name that follows it", () => {
    expect(fileName("markdown")).toBe("gufo-codigo.md");
    expect(fileName("python main.py")).toBe("main.py");
    expect(fileName('ts title="api.ts"')).toBe("api.ts");
    expect(fileName("")).toBe("gufo-codigo.txt");
    expect(fileName("constructor")).toBe("gufo-codigo.txt");
  });

  it("keeps only a plain file name", () => {
    expect(fileName("sh ../../etc/run.sh")).toBe("run.sh");
    expect(fileName("sh .bashrc")).toBe("gufo-codigo.sh");
  });

  it("offers both actions on a fenced block", () => {
    const html = renderMarkdown('```md notas".md\n# Hola\n```');
    expect(html).toContain('data-action="save" data-name="notas.md"');
    expect(html).toContain('data-action="copy"');
  });
});
