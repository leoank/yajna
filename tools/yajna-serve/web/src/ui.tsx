// What is a notebook's: a status, a row of a page, a line of the log, and the HTML the server made of
// markdown, whose links stay in the app. The parts under them are in parts.tsx.

import { useEffect, useMemo, useRef, type ReactNode } from 'react';
import { Folder } from 'lucide-react';
import { prefetchPage, type Folder as FolderAt, type LogLine, type Summary } from './api';
import { base, notebookBase } from './base';
import { fileTo, Link, navigate, routeOfHref } from './router';
import { Row } from './parts';
import { useAppearance } from './theme';
import { line, plural, under } from './words';

/** A page's status, its outcome, and that a conclusion is an agent's draft; each word's colour is
 * tokens.css's to say (`data-is`). */
export function Status({ s, outcome, draft }: { s?: string | null; outcome?: string | null; draft?: boolean }) {
  return (
    <>
      {s && <Chip is={s} dot />}
      {outcome && <Chip is={outcome} />}
      {draft && <Chip is="draft" title="An agent's conclusion, waiting for your approval" />}
    </>
  );
}
export const Chip = ({ is, dot, title, children }: { is: string; dot?: boolean; title?: string; children?: ReactNode }) => (
  <span className="chip" data-is={is} title={title}>
    {dot && <span className="dot" />}
    {children ?? is.replace(/_/g, ' ')}
  </span>
);

/** How much of a phase is done. */
export function Meter({ done, total, what }: { done: number; total: number; what: string }) {
  if (!total) return null;
  return <progress className="meter" value={done} max={total} title={`${done} of ${plural(total, what)} done`} aria-label={`${done} of ${plural(total, what)} done`} />;
}

/** A link to a page that reads it on hover, so it opens at once. */
export function PageLink({ id, children, className }: { id: string; children?: ReactNode; className?: string }) {
  return (
    <Link to={`p/${id}`} className={className} onMouseEnter={() => prefetchPage(id)} onFocus={() => prefetchPage(id)}>
      {children ?? id}
    </Link>
  );
}

/** `rel` (a relative URL as markdown wrote it) from the files-view directory `dir`
 * (`<root>/<path>`), as a files-view path; null for anything else: absolute, another
 * scheme, an anchor, or above the root. */
export function fromDir(dir: string, rel: string): string | null {
  if (!rel || /^([a-z][a-z0-9+.-]*:|[/#?])/i.test(rel)) return null;
  const out = dir.split('/').filter(Boolean);
  for (const seg of rel.replace(/[?#].*$/, '').split('/')) {
    let s: string;
    try {
      s = decodeURIComponent(seg);
    } catch {
      return null;
    }
    if (s === '' || s === '.') continue;
    if (s === '..') {
      if (out.length <= 1) return null;
      out.pop();
    } else out.push(s);
  }
  return out.length > 1 ? out.join('/') : null;
}

/** The words of a search as one pattern that finds any of them, ignoring case; null for
 * no words. */
export function wordsOf(query: string): RegExp | null {
  const words = query.trim().split(/\s+/).filter(Boolean).map((w) => w.replace(/[.*+?^${}()|[\]\\]/g, '\\$&'));
  return words.length ? new RegExp(`(${words.join('|')})`, 'gi') : null;
}

/** Text with the words of `query` marked. */
export function Marked({ text, query }: { text: string; query?: string }) {
  const re = query ? wordsOf(query) : null;
  if (!re) return <>{text}</>;
  return <>{text.split(re).map((part, i) => (i % 2 ? <mark key={i}>{part}</mark> : part))}</>;
}

/** The rendered HTML with its relative images served from the files API and its relative
 * links opening in the files view (with `dir`), and the words of `mark` marked in its
 * text; parsed in a template, so nothing loads before it is rewritten. */
function rewrite(html: string, dir?: string, mark?: string, elsewhere?: string, fold: string[] = []): string {
  const t = document.createElement('template');
  t.innerHTML = html;
  const re = mark ? wordsOf(mark) : null;
  if (re) {
    const walk = document.createTreeWalker(t.content, NodeFilter.SHOW_TEXT);
    const texts: Text[] = [];
    while (walk.nextNode()) texts.push(walk.currentNode as Text);
    for (const node of texts) {
      const parts = (node.data ?? '').split(re);
      if (parts.length < 2) continue;
      node.replaceWith(...parts.map((p, i) => (i % 2 ? Object.assign(document.createElement('mark'), { textContent: p }) : document.createTextNode(p))));
    }
  }
  // what the app lists itself, beside the page, is folded in it: once is enough
  for (const h of t.content.querySelectorAll('h2')) {
    if (!fold.includes(h.textContent?.trim() ?? '')) continue;
    const box = document.createElement('details');
    box.append(Object.assign(document.createElement('summary'), { textContent: h.textContent }));
    for (let n = h.nextSibling; n && (n as Element).tagName !== 'H2'; n = h.nextSibling) box.append(n);
    h.replaceWith(box);
  }
  // links of a line read in a project's own worktree open there (ADR-0043)
  if (elsewhere) {
    for (const a of t.content.querySelectorAll('a[href]')) {
      const to = routeOfHref(a.getAttribute('href') ?? '');
      if (to) a.setAttribute('href', `${elsewhere}/${to}`);
    }
  }
  if (!dir) return t.innerHTML;
  for (const img of t.content.querySelectorAll('img[src]')) {
    const p = fromDir(dir, img.getAttribute('src') ?? '');
    if (p) img.setAttribute('src', `${base}/api/files/raw?path=${encodeURIComponent(p)}`);
    img.setAttribute('loading', 'lazy');
  }
  for (const video of t.content.querySelectorAll('video[src]')) {
    const p = fromDir(dir, video.getAttribute('src') ?? '');
    if (p) video.setAttribute('src', `${base}/api/files/raw?path=${encodeURIComponent(p)}`);
  }
  for (const a of t.content.querySelectorAll('a[href]')) {
    const href = a.getAttribute('href') ?? '';
    if (routeOfHref(href)) continue;
    const p = fromDir(dir, href);
    if (p) a.setAttribute('href', fileTo(p));
  }
  return t.innerHTML;
}

/** HTML the server rendered (yajna's own markdown renderer, raw HTML shown as text); its
 * links to pages and files open in the app. With `dir`, the files-view directory the
 * markdown came from, its relative images and links are taken from there; the sections in
 * `fold` are closed until they are opened. */
export function Html({ html, className = 'prose', dir, mark, elsewhere, fold }: { html: string; className?: string; dir?: string; mark?: string; elsewhere?: string; fold?: string[] }) {
  const folded = fold?.join('\n');
  const shown = useMemo(() => (dir || mark || elsewhere || folded ? rewrite(html, dir, mark, elsewhere, folded?.split('\n')) : html), [html, dir, mark, elsewhere, folded]);
  // one object as long as the HTML is the same: React sets it again for another, and the diagrams drawn in it
  // would be their sources again
  const inner = useMemo(() => ({ __html: shown }), [shown]);
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const el = ref.current;
    if (!el) return;
    const click = (e: MouseEvent) => {
      const a = (e.target as HTMLElement).closest('a');
      if (!a || e.metaKey || e.ctrlKey || e.button !== 0) return;
      const to = routeOfHref(a.getAttribute('href') ?? '');
      if (to) {
        e.preventDefault();
        navigate(to);
      }
    };
    const hover = (e: MouseEvent) => {
      const a = (e.target as HTMLElement).closest('a');
      const to = a && routeOfHref(a.getAttribute('href') ?? '');
      if (to?.startsWith('p/')) prefetchPage(to.slice(2));
    };
    el.addEventListener('click', click);
    el.addEventListener('mouseover', hover);
    return () => {
      el.removeEventListener('click', click);
      el.removeEventListener('mouseover', hover);
    };
  }, []);
  // mermaid blocks drawn as diagrams, the library loaded only when there is one; drawn
  // again from their sources when the app turns light or dark
  const { dark } = useAppearance();
  const drawnDark = useRef(dark);
  useEffect(() => {
    const el = ref.current;
    if (!el) return;
    if (drawnDark.current !== dark && el.querySelector('.mermaid, .mermaid-error')) el.innerHTML = shown;
    drawnDark.current = dark;
    const blocks = [...el.querySelectorAll<HTMLElement>('pre > code.language-mermaid')];
    if (blocks.length) void import('./mermaid').then((m) => m.drawMermaid(blocks));
  }, [shown, dark]);
  return <div ref={ref} className={className} dangerouslySetInnerHTML={inner} />;
}

/** Log lines grouped by day, newest first as given. */
export function Log({ lines, mark }: { lines: LogLine[]; mark?: string }) {
  const days = [...new Set(lines.map((l) => l.date))];
  return (
    <div className="log">
      {days.map((day) => (
        <div key={day}>
          <h3 className="log-day">{day}</h3>
          {lines.filter((l) => l.date === day).map((l, i) => (
            <div className="log-line" key={i}>
              <span className="time">{l.time}</span>
              <div>
                <Html html={l.html} className="what" mark={mark} elsewhere={l.scope ? `${notebookBase}/project/${encodeURIComponent(l.scope)}` : undefined} />
                <div className="who">
                  {l.author}
                  {l.worktree && <span title="Read from the project's own worktree"> · {l.worktree}</span>}
                </div>
              </div>
            </div>
          ))}
        </div>
      ))}
    </div>
  );
}

/** Inline markdown in a line of text (a page's `asks:` and `found:`), for a row that is a link
 * itself: code and emphasis, and `[[links]]` as their names. */
export function Inline({ children }: { children: string }) {
  const parts = children.split(/(`[^`]+`|\*\*[^*]+\*\*|\*[^*\s][^*]*\*|\[\[[^\]]+\]\])/);
  return (
    <>
      {parts.map((p, i) => {
        if (i % 2 === 0) return p;
        if (p[0] === '`') return <code key={i}>{p.slice(1, -1)}</code>;
        if (p.startsWith('**')) return <b key={i}>{p.slice(2, -2)}</b>;
        if (p[0] === '*') return <i key={i}>{p.slice(1, -1)}</i>;
        const [id, label] = p.slice(2, -2).split('|');
        return label ?? id;
      })}
    </>
  );
}

/** A row of a list of pages: its one line, its ID beside it, what came of it, its status. */
export function PageRow({ p, mark, snippet }: { p: Summary; mark?: string; snippet?: string | null }) {
  const read = () => prefetchPage(p.id);
  const more = under(p);
  return (
    <Row to={`p/${p.id}`} className="page-row" onMouseEnter={read} onFocus={read}>
      <span className="id">{p.id}</span>
      <span className="grow">
        <span className="t">{mark ? <Marked text={line(p)} query={mark} /> : <Inline>{line(p)}</Inline>}</span>
        {snippet ? <span className="snip"><Marked text={snippet} query={mark} /></span> : more && <span className="t2"><Inline>{more}</Inline></span>}
      </span>
      <span className="chips"><Status s={p.status} outcome={p.outcome} draft={p.draft} /></span>
    </Row>
  );
}

/** A project's folders in the files view, each a card. */
export function Folders({ folders }: { folders: FolderAt[] }) {
  return (
    <div className="folders">
      {folders.map((f) => (
        <Link key={f.path} className="card folder" to={fileTo(f.path)}>
          <Folder size={18} className="muted" />
          <span className="grow">
            <span className="t">{f.label}</span>
            <span className="t2">{f.path}</span>
          </span>
        </Link>
      ))}
    </div>
  );
}
