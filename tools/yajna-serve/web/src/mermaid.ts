// Mermaid diagrams: a ```mermaid block in rendered markdown is drawn in its place, and `diagram.tsx` draws one
// of its own. Split off by the bundler and loaded only when a page has one.

import mermaid from 'mermaid';
import { isDark } from './theme';

let drawn = 0;

/** A diagram as SVG; throws when its source is none. `strict` keeps it from running script or carrying
 * raw HTML, since the markdown may be a file a run wrote. */
export async function svgOf(source: string): Promise<string> {
  mermaid.initialize({
    startOnLoad: false,
    securityLevel: 'strict',
    theme: isDark() ? 'dark' : 'default',
  });
  const id = `mermaid-${++drawn}`;
  try {
    return (await mermaid.render(id, source)).svg;
  } catch (e) {
    // mermaid leaves its scratch element behind when a diagram fails
    document.getElementById(`d${id}`)?.remove();
    document.getElementById(id)?.remove();
    throw e;
  }
}

/** Draw each `code.language-mermaid` block, replacing its `<pre>`; one that does not parse
 * keeps its source with the error under it. */
export async function drawMermaid(blocks: HTMLElement[]): Promise<void> {
  for (const code of blocks) {
    const pre = code.closest('pre') ?? code;
    if (!pre.isConnected) continue;
    try {
      const figure = document.createElement('div');
      figure.className = 'mermaid';
      figure.innerHTML = await svgOf(code.textContent ?? '');
      pre.replaceWith(figure);
    } catch (e) {
      const note = document.createElement('div');
      note.className = 'mermaid-error';
      note.textContent = `Mermaid could not draw this: ${e instanceof Error ? e.message : String(e)}`;
      pre.after(note);
    }
  }
}
