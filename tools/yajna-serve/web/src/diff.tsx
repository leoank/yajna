// A diff in one column, the same for git's unified diff of a file (changes.tsx) and a review's file
// at two commits (review.tsx, linediff.ts): old and new line numbers, then the line. Where a comment
// can be made, its lines are picked with a click or from the keyboard: one Tab stop, the arrows move,
// Enter picks a line and then the other end of a range.

import { useMemo, useState, type KeyboardEvent, type ReactNode } from 'react';
import type { Diff } from './api';
import type { DHunk, DLine } from './linediff';
import { Field, WriteError } from './parts';

export interface Hunk extends DHunk {
  title?: string;
  /** git's name for it, to stage it alone */
  id?: string;
}

/** A unified diff as hunks, with what git says of the file itself. */
export function parseUnified(d: Diff): { hunks: Hunk[]; notes: string[] } {
  const hunks: Hunk[] = [];
  const notes: string[] = [];
  let a = 0;
  let b = 0;
  for (const text of d.diff.split('\n')) {
    const m = /^@@ -(\d+)(?:,\d+)? \+(\d+)(?:,\d+)? @@(.*)$/.exec(text);
    const cur = hunks[hunks.length - 1];
    if (m) {
      a = Number(m[1]);
      b = Number(m[2]);
      hunks.push({ title: m[3].trim() || undefined, id: d.hunks[hunks.length]?.id, lines: [] });
    } else if (!cur) {
      if (/^(new file|deleted file|rename from|rename to|similarity|Binary files|old mode|new mode)/.test(text)) notes.push(text);
    } else if (text.startsWith('+')) cur.lines.push({ op: '+', b: b++, text: text.slice(1) });
    else if (text.startsWith('-')) cur.lines.push({ op: '-', a: a++, text: text.slice(1) });
    else if (text.startsWith(' ')) cur.lines.push({ op: ' ', a: a++, b: b++, text: text.slice(1) });
    else if (text.startsWith('\\')) cur.lines.push({ op: ' ', text: text.slice(2) });
  }
  return { hunks, notes };
}

export type Lines = [number, number];
export const linesText = (s: Lines) => (s[0] === s[1] ? `line ${s[0]}` : `lines ${s[0]} to ${s[1]}`);
/** `path:9-12`, as `yajna review comment --at` takes it. */
export const atText = (path: string, s: Lines) => (s[0] === s[1] ? `${path}:${s[0]}` : `${path}:${s[0]}-${s[1]}`);

/** The lines picked for a comment: the first pick starts a range, the next ends it. */
export function usePick() {
  const [sel, setSel] = useState<Lines | null>(null);
  const pick = (n: number) => setSel((s) => (!s || s[0] !== s[1] ? [n, n] : [Math.min(s[0], n), Math.max(s[0], n)]));
  return { sel, pick, clear: () => setSel(null) };
}

export function DiffView({ hunks, notes = [], action, sel, pick, after }: { hunks: Hunk[]; notes?: string[]; action?: (h: Hunk) => ReactNode; sel?: Lines | null; pick?: (n: number) => void; after?: (l: DLine) => ReactNode }) {
  const canPick = (l: DLine) => !!pick && l.op !== '-' && !!l.b;
  const first = useMemo(() => hunks.flatMap((h) => h.lines).find((l) => l.op !== '-' && l.b)?.b, [hunks]);
  const [focus, setFocus] = useState<number | null>(null);
  const onKeyDown = (e: KeyboardEvent<HTMLDivElement>) => {
    const here = (e.target as HTMLElement).closest<HTMLElement>('.pickable');
    if (!here) return;
    const all = [...e.currentTarget.querySelectorAll<HTMLElement>('.pickable')];
    const at = all.indexOf(here);
    const go: Record<string, number> = { ArrowDown: at + 1, ArrowUp: at - 1, Home: 0, End: all.length - 1, PageDown: Math.min(at + 20, all.length - 1), PageUp: Math.max(at - 20, 0) };
    if (e.key in go) {
      e.preventDefault();
      all[go[e.key]]?.focus();
    } else if (e.key === 'Enter' || e.key === ' ') {
      e.preventDefault();
      pick?.(Number(here.dataset.line));
    }
  };
  return (
    <>
      <div className="card diff" onKeyDown={onKeyDown}>
        {notes.length > 0 && <div className="diff-notes">{notes.map((t, i) => <div key={i}>{t}</div>)}</div>}
        {hunks.map((h, i) => (
          <div key={h.id ?? i}>
            <div className="hunk">
              <span className="grow">⋯ {h.title ?? (h.lines[0]?.b ? `line ${h.lines[0].b}` : '')}</span>
              {action?.(h)}
            </div>
            {h.lines.map((l, j) => {
              const picks = canPick(l);
              const picked = !!sel && !!l.b && l.op !== '-' && l.b >= sel[0] && l.b <= sel[1];
              const cls = `diff-line ${l.op === '+' ? 'add' : l.op === '-' ? 'del' : ''}${picked ? ' picked' : ''}${picks ? ' pickable' : ''}`;
              const can = picks ? { role: 'button', tabIndex: l.b === (focus ?? first) ? 0 : -1, 'data-line': l.b, 'aria-pressed': picked, onClick: () => pick!(l.b!), onFocus: () => setFocus(l.b!) } : {};
              return (
                <div key={j}>
                  <div className={cls} {...can}>
                    <span className="no">{l.a ?? ''}</span>
                    <span className="no">{l.op === '-' ? '' : l.b ?? ''}</span>
                    <span className="code">{l.text}</span>
                  </div>
                  {after?.(l)}
                </div>
              );
            })}
          </div>
        ))}
      </div>
      {pick && !sel && hunks.length > 0 && <p className="hint">Pick a line, then another, to comment on them.</p>}
    </>
  );
}

/** What is written about the lines picked. `where` says which review it goes to. */
export function CommentOn({ sel, at, where, send, busy, error, cancel, off }: { sel: Lines; at: string; where?: ReactNode; send: (text: string) => void; busy: boolean; error: unknown; cancel: () => void; off?: boolean }) {
  const [text, setText] = useState('');
  const go = () => text.trim() && !busy && !off && send(text.trim());
  return (
    <div className="card pad comment-box">
      <div className="line">
        <b className="grow">
          Comment on {linesText(sel)} <span className="aside">{at}</span>
        </b>
        {where}
      </div>
      <Field label={`Comment on ${linesText(sel)}`} rows={3} autoFocus placeholder="What should change, and why" value={text} onChange={setText} send={go} />
      <div className="line end">
        <WriteError error={error} />
        <button type="button" className="btn" onClick={cancel}>Cancel</button>
        <button type="button" className="btn primary" disabled={!text.trim() || busy || off} onClick={go}>Comment</button>
      </div>
    </div>
  );
}
