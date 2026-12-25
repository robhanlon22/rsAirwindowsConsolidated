import { readFileSync } from 'node:fs';
import { Marked } from 'marked';
import { repo } from './manual';

// Render the Markdown shipped with the same build. Resolve repository links
// from the original file, and keep on-page anchors local to the manual.
export function renderMarkdown(path: string, omitTitle = false) {
  const files = repo + '/blob/main/' + path;
  const ids = new Set<string>();
  const markdown = new Marked({
    renderer: {
      heading({ depth, text, tokens }) {
        // Preserve GitHub-style links between sections, including duplicate headings.
        if (depth === 1 && omitTitle) return '';
        const base = text
          .toLowerCase()
          .replace(/[^\p{L}\p{N} _-]/gu, '')
          .replaceAll(' ', '-');
        let id = base;
        for (let n = 1; ids.has(id); n++) id = base + '-' + n;
        ids.add(id);
        return `<h${depth} id="${id}">${this.parser.parseInline(tokens)}</h${depth}>\n`;
      },
    },
    walkTokens(token) {
      if (token.type === 'link' && !token.href.startsWith('#')) {
        token.href = new URL(token.href, files).href;
      }
    },
  });
  return markdown.parse(readFileSync('../' + path, 'utf8'), { async: false });
}
