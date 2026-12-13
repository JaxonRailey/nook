import DOMPurify from "dompurify";
import { Marked } from "marked";
import { highlight } from "./highlight";
import { t } from "./i18n";

const esc = (s: string) => s.replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]!);

const marked = new Marked({
  gfm: true,
  breaks: true,
  renderer: {
    // Code blocks get a header with the language and a copy button (handled by click delegation in the chat view).
    code({ text, lang, escaped }) {
      const label = esc((lang ?? "").split(/\s/)[0]);
      return `<div class="codeblock"><div class="codehead"><span>${label}</span><button type="button" data-copy>${t("copy")}</button></div><pre><code>${escaped ? text : highlight(text, lang)}</code></pre></div>`;
    },
  },
});

/** Markdown -> sanitized HTML. Model output is untrusted, so everything goes through DOMPurify. */
export function render(markdown: string): string {
  return DOMPurify.sanitize(marked.parse(markdown, { async: false }));
}
