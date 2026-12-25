import MarkdownIt from "markdown-it";

// Raw HTML stays text, so nothing a model writes can run. Images would be
// fetched from wherever it says, so they stay as links.
const markdown = new MarkdownIt({ html: false, linkify: true, breaks: true }).disable("image");

export const renderMarkdown = (text: string) => markdown.render(text);

/** Whether a link may be opened in the system browser. */
export const isExternal = (href: string) => /^(https?|mailto):/i.test(href);
