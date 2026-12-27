// The parts every screen is made of, one of each: a row that opens something, a menu, a choice of a
// few, what shows while a thing loads, when there is none of it, when it failed or is not there, a
// command to copy, a list's next window. What is particular to a notebook is in ui.tsx.

import { useEffect, useId, useRef, useState, type CSSProperties, type KeyboardEvent, type ReactNode } from 'react';
import { Check, Copy, RefreshCw } from 'lucide-react';
import { ApiError, type Windows } from './api';
import { Link } from './router';

/** A row of a list: a link when it goes somewhere (`to`, in the app; `href`, anywhere), a button when
 * it does something, a line otherwise. `side` is beside the row and not part of what opens. */
export function Row({ to, href, onClick, side, className = '', children, ...rest }: { to?: string; href?: string; onClick?: () => void; side?: ReactNode; className?: string; children: ReactNode; title?: string; onMouseEnter?: () => void; onFocus?: () => void }) {
  const cls = `row ${className}`;
  const inner =
    to !== undefined ? <Link to={to} className={cls} {...rest}>{children}</Link>
    : href !== undefined ? <a href={href} className={cls} {...rest}>{children}</a>
    : onClick ? <button type="button" className={cls} onClick={onClick} {...rest}>{children}</button>
    : <div className={cls} {...rest}>{children}</div>;
  if (side === undefined || side === null || side === false) return inner;
  return (
    <div className="row-with-side">
      {inner}
      <div className="side">{side}</div>
    </div>
  );
}

/** A screen's title, with what is above it and under it. */
export function Head({ title, crumbs, children }: { title: ReactNode; crumbs?: ReactNode; children?: ReactNode }) {
  return (
    <div className="page-head">
      {crumbs && <div className="crumbs">{crumbs}</div>}
      <h1 className="title">{title}</h1>
      {children && <div className="line">{children}</div>}
    </div>
  );
}

/** A heading over a list: its count, a word about it, and what can be done with all of it. */
export function Section({ title, n, about, children }: { title: string; n?: ReactNode; about?: ReactNode; children?: ReactNode }) {
  return (
    <div className="section-head">
      <h2 className="section">
        {title} {n !== undefined && <span className="n">{n}</span>}
      </h2>
      {children}
      {about && <div className="about">{about}</div>}
    </div>
  );
}

/** A choice of a few things shown side by side. */
export function Segmented<T extends string>({ label, options, value, onChange, small }: { label: string; options: { value: T; label: string; icon?: ReactNode; extra?: ReactNode }[]; value: T | null; onChange: (v: T) => void; small?: boolean }) {
  return (
    <div className={`segs${small ? ' small' : ''}`} role="group" aria-label={label}>
      {options.map((o) => (
        <button key={o.value} type="button" aria-pressed={value === o.value} title={o.icon ? o.label : undefined} aria-label={o.icon ? o.label : undefined} onClick={() => onChange(o.value)}>
          {o.icon ?? o.label}
          {o.extra}
        </button>
      ))}
    </div>
  );
}

/** A button that opens a menu of links. The arrows move in it, Escape closes it and gives the button
 * its focus back, a click outside closes it. */
export function Menu({ label, className = '', button, children }: { label: string; className?: string; button: ReactNode; children: ReactNode }) {
  const [open, setOpen] = useState(false);
  const box = useRef<HTMLDivElement>(null);
  const opener = useRef<HTMLButtonElement>(null);
  const items = () => [...(box.current?.querySelectorAll<HTMLElement>('[role="menuitem"]') ?? [])];
  useEffect(() => {
    if (!open) return;
    // at the one that is shown: a focus elsewhere looks like a choice that was made
    const all = items();
    (all.find((i) => i.ariaCurrent) ?? all[0])?.focus();
    const outside = (e: MouseEvent) => !box.current?.contains(e.target as Node) && setOpen(false);
    document.addEventListener('mousedown', outside);
    return () => document.removeEventListener('mousedown', outside);
  }, [open]);
  const onKeyDown = (e: KeyboardEvent) => {
    if (!open) return;
    const all = items();
    const at = all.indexOf(document.activeElement as HTMLElement);
    const go: Record<string, number> = { ArrowDown: (at + 1) % all.length, ArrowUp: (at - 1 + all.length) % all.length, Home: 0, End: all.length - 1 };
    if (e.key in go) {
      e.preventDefault();
      all[go[e.key]]?.focus();
    } else if (e.key === 'Escape' || e.key === 'Tab') {
      // Escape is the menu's here, not the drawer's it may be in
      if (e.key === 'Escape') e.stopPropagation();
      setOpen(false);
      opener.current?.focus();
    }
  };
  return (
    <div className="menu-box" ref={box} onKeyDown={onKeyDown}>
      <button ref={opener} type="button" className={`menu-button ${className}`} onClick={() => setOpen(!open)} aria-expanded={open} aria-haspopup="menu" title={label}>
        {button}
      </button>
      {open && <div className="menu" role="menu" aria-label={label}>{children}</div>}
    </div>
  );
}
export function MenuItem({ href, on, icon, label, sub, nested }: { href: string; on?: boolean; icon?: ReactNode; label: string; sub?: string; nested?: boolean }) {
  return (
    <a className={`menu-item${nested ? ' nested' : ''}`} href={href} role="menuitem" tabIndex={-1} aria-current={on || undefined}>
      <span className="tick">{on && <Check size={14} />}</span>
      {icon}
      <span className="label">
        {label}
        {sub && <span className="sub">{sub}</span>}
      </span>
    </a>
  );
}

// --- loading, none, failed, not there --------------------------------------------------

/** One grey line of what is coming: `w` its width in percent of its place, or in pixels as `px`. */
export function Sk({ w = 100, px, kind = 'line' }: { w?: number; px?: number; kind?: 'line' | 'title' | 'chip' }) {
  return <span className={`sk ${kind}`} style={{ '--w': px ? `${px}px` : `${w}%` } as CSSProperties} />;
}

/** The shape of what is coming, shimmering: rows of a list, lines of a text, or a page. */
export function Skeleton({ of, n = 6 }: { of: 'rows' | 'text' | 'page'; n?: number }) {
  if (of === 'rows')
    return (
      <div className="card" aria-busy="true">
        {Array.from({ length: n }, (_, i) => (
          <div className="row" key={i}>
            <Sk px={84} />
            <span className="grow"><Sk w={55 + ((i * 17) % 35)} /></span>
            <Sk px={58} kind="chip" />
          </div>
        ))}
      </div>
    );
  const text = [92, 88, 95, 70, 84, 60].slice(0, n).map((w, i) => <Sk key={i} w={w} />);
  if (of === 'text') return <div className="stack" aria-busy="true">{text}</div>;
  return (
    <div className="stack wide" aria-busy="true">
      <Sk px={180} />
      <Sk w={62} kind="title" />
      <div className="line"><Sk px={70} kind="chip" /><Sk px={90} kind="chip" /></div>
      {text}
    </div>
  );
}

/** What would be here, and how it gets here. */
export const Empty = ({ children }: { children: ReactNode }) => <div className="card empty">{children}</div>;

/** An address that names nothing: what it was, and a way back. */
export function NotFound({ what }: { what: string }) {
  return (
    <Empty>
      There is nothing here: <code>{what}</code>. <Link to="">Back to the overview</Link>
    </Empty>
  );
}

/** Something could not be read: what, and the control that tries again. */
export function Failed({ error, retry }: { error: unknown; retry?: () => void }) {
  const why = error instanceof Error ? error.message : String(error);
  return (
    <div className="error" role="alert">
      <span className="grow">This could not be read: {why}.</span>
      {retry && (
        <button type="button" className="btn small" onClick={() => retry()}>
          <RefreshCw size={13} /> Retry
        </button>
      )}
    </div>
  );
}

/** What a list shows in each of its states: its skeleton, why it failed, that there is none, or it. */
export function States<T>({ of, error, retry, skeleton = <Skeleton of="rows" />, missing, children }: { of: T | undefined; error: unknown; retry: () => void; skeleton?: ReactNode; missing?: string; children: (data: T) => ReactNode }) {
  if (of !== undefined) return <>{children(of)}</>;
  if (missing !== undefined && error instanceof ApiError && error.status === 404) return <NotFound what={missing} />;
  return error ? <Failed error={error} retry={retry} /> : <>{skeleton}</>;
}

/** Why something was not written. */
export function WriteError({ error }: { error: unknown }) {
  if (!error) return null;
  return <span className="write-error" role="alert">{error instanceof Error ? error.message : String(error)}</span>;
}

/** The button that reads a list's next window. */
export function More({ list, label = 'More' }: { list: Pick<Windows<unknown>, 'hasMore' | 'loadingMore' | 'more'>; label?: string }) {
  if (!list.hasMore) return null;
  return (
    <div className="more">
      <button type="button" className="btn" disabled={list.loadingMore} onClick={list.more}>
        {list.loadingMore ? 'Loading…' : label}
      </button>
    </div>
  );
}

// --- text to copy and to write -----------------------------------------------------------

/** A command to run elsewhere, and a button that copies it. */
export function Command({ children }: { children: string }) {
  const [copied, setCopied] = useState(false);
  const copy = () =>
    navigator.clipboard?.writeText(children).then(
      () => {
        setCopied(true);
        setTimeout(() => setCopied(false), 1500);
      },
      () => {},
    );
  return (
    <span className="command">
      <code>{children}</code>
      <button type="button" className="icon-btn" onClick={copy} aria-label={copied ? 'Copied' : 'Copy the command'} title={copied ? 'Copied' : 'Copy'}>
        {copied ? <Check size={14} /> : <Copy size={14} />}
      </button>
    </span>
  );
}

/** A labelled box to write in, one line or several. In several, ⌘ or Ctrl with Enter sends; with
 * `enterSends`, Enter alone does and Shift with it starts a line. */
export function Field({ label, value, onChange, rows, placeholder, send, enterSends, autoFocus, showLabel }: { label: string; value: string; onChange: (v: string) => void; rows?: number; placeholder?: string; send?: () => void; enterSends?: boolean; autoFocus?: boolean; showLabel?: boolean }) {
  const id = useId();
  const onKeyDown = (e: KeyboardEvent) => {
    if (!send || e.key !== 'Enter' || e.nativeEvent.isComposing) return;
    if (enterSends ? !e.shiftKey : e.metaKey || e.ctrlKey) {
      e.preventDefault();
      send();
    }
  };
  const same = { id, className: 'input', value, placeholder, autoFocus, onKeyDown };
  return (
    <>
      <label htmlFor={id} className={showLabel ? 'label' : 'unseen'}>{label}</label>
      {rows ? <textarea {...same} rows={rows} onChange={(e) => onChange(e.target.value)} /> : <input {...same} onChange={(e) => onChange(e.target.value)} />}
    </>
  );
}

/** A path with its directory in grey, cut in the middle when it is long. */
export function PathText({ path }: { path: string }) {
  const cut = path.lastIndexOf('/') + 1;
  return (
    <span className="path" title={path}>
      {cut > 0 && <span className="dir">{path.slice(0, cut)}</span>}
      <span className="name">{path.slice(cut)}</span>
    </span>
  );
}

const FILE_STATUS: Record<string, string> = { M: 'modified', T: 'type changed', A: 'added', D: 'deleted', R: 'renamed', C: 'copied', U: 'conflicted', '?': 'untracked' };
/** What happened to a file, as git's one letter. */
export const FileStatus = ({ s }: { s: string }) => (
  <span className={`file-status f-${s === '?' ? 'new' : s}`} title={FILE_STATUS[s] ?? s} aria-label={FILE_STATUS[s] ?? s}>
    {s}
  </span>
);
