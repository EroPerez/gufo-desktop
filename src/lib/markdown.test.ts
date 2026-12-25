import { describe, expect, it } from "vitest";
import { isExternal, renderMarkdown } from "./markdown";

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
