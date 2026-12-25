// A look at what a link leads to, without leaving the screen: a card while the pointer rests on it, which can
// be kept open beside the screen (panel.tsx).

import { useEffect, useRef, useState } from 'react';
import { ArrowRight, PanelRight } from 'lucide-react';
import { useDir, usePage, useStat } from './api';
import { FileView } from './fileview';
import { beside, Panel } from './panel';
import { Row, Skeleton, States } from './parts';
import { fileTo, linesOf, Link, placeOf } from './router';
import { Html, Inline, Status } from './ui';

/** What a place in the app can be shown as here: a page by its ID, or a file; null for a screen. */
function seen(to: string): { page: string } | { file: string } | null {
  const [path] = to.split('#');
  const [head, ...rest] = path.split('/');
  const tail = decodeURIComponent(rest.join('/'));
  if (!tail) return null;
  if (head === 'files') return { file: tail };
  return ['p', 'reviews', 'learn'].includes(head) ? { page: tail } : null;
}
export const canPeek = (to: string) => seen(to) !== null;
const nameOf = (to: string) => {
  const s = seen(to);
  return !s ? to : 'page' in s ? s.page : (s.file.split('/').pop() ?? s.file);
};

/** What is there, in short. */
export function Peeked({ to }: { to: string }) {
  const s = seen(to);
  if (!s) return null;
  return 'page' in s ? <PagePeek id={s.page} /> : <FilePeek path={s.file} to={to} />;
}

function PagePeek({ id }: { id: string }) {
  const { data, error, refetch } = usePage(id);
  return (
    <States of={data?.id === id ? data : undefined} error={error} retry={refetch} skeleton={<Skeleton of="text" />} missing={id}>
      {(p) => (
        <div className="stack wide">
          <div className="line"><span className="id">{p.id}</span><Status s={p.status} outcome={p.outcome} draft={p.draft} /></div>
          <b className="peek-title"><Inline>{p.title === p.id ? (p.asks ?? p.id) : p.title}</Inline></b>
          {p.found && <p className="aside"><Inline>{p.found}</Inline></p>}
          <Html html={p.html} dir={p.dir ?? undefined} />
        </div>
      )}
    </States>
  );
}

function FilePeek({ path, to }: { path: string; to: string }) {
  const { data, error, refetch } = useStat(path);
  return (
    <States of={data} error={error} retry={refetch} skeleton={<Skeleton of="text" />} missing={path}>
      {(st) => (st.kind === 'dir' ? <DirPeek path={path} /> : <div className="stack"><FileView key={to} apart st={st} lines={linesOf(to)} /></div>)}
    </States>
  );
}

function DirPeek({ path }: { path: string }) {
  const { items } = useDir(path);
  return <div className="card">{items?.map((e) => <Row key={e.name} to={fileTo(`${path}/${e.name}`)}><span className="t">{e.name}{e.kind === 'dir' && '/'}</span></Row>)}</div>;
}

/** A link looked at beside the screen. */
export function PeekPanel({ to }: { to: string }) {
  // a link in what is looked at is looked at here too
  const inside = (e: React.MouseEvent) => peekOn(e, true);
  return (
    <Panel title={<span className="id">{nameOf(to)}</span>} action={<Link className="btn small" to={to}>Open <ArrowRight size={13} /></Link>}>
      <div className="panel-body" onClickCapture={inside}><Peeked to={to} /></div>
    </Panel>
  );
}

/** A plain click on a link to a page or a file shows it beside the screen; whether it did. */
export function peekOn(e: React.MouseEvent, on = false): boolean {
  if (e.button !== 0 || e.metaKey || e.ctrlKey || e.shiftKey || e.altKey) return false;
  const a = (e.target as Element).closest('a');
  const to = a && !a.hasAttribute('download') ? placeOf(a) : null;
  if (!to || !canPeek(to)) return false;
  e.preventDefault();
  e.stopPropagation();
  beside({ of: 'link', to }, on);
  return true;
}

/** The links a rest of the pointer opens: those in text. A row of a list says itself what it leads to. */
const TEXT = '.prose, .what, .said, .option-text, .claim, .fields, .crumbs';
const AFTER = 450;
const LEFT = 250;
const canHover = matchMedia('(hover: hover)');

/** The card over the link the pointer rests on. */
export function Hover() {
  const [at, setAt] = useState<{ to: string; box: DOMRect } | null>(null);
  const card = useRef<HTMLDivElement>(null);
  useEffect(() => {
    let timer: ReturnType<typeof setTimeout> | undefined;
    let link: Element | null = null;
    const over = (e: MouseEvent) => {
      if (!canHover.matches) return;
      const on = e.target as Element;
      if (card.current?.contains(on)) return clearTimeout(timer);
      const a = on.closest?.('a') ?? null;
      if (a && a === link) return;
      link = a;
      clearTimeout(timer);
      const to = a?.closest(TEXT) ? placeOf(a) : null;
      if (a && to && canPeek(to)) timer = setTimeout(() => setAt({ to, box: a.getBoundingClientRect() }), AFTER);
      else timer = setTimeout(() => setAt(null), LEFT);
    };
    const off = (e: Event) => {
      if (e.type === 'scroll') {
        // the card is where its link was; one still to come is put where the link is by then
        if (!card.current?.contains(e.target as Node)) setAt(null);
        return;
      }
      if (e.type === 'keydown' && (e as KeyboardEvent).key !== 'Escape') return;
      clearTimeout(timer);
      link = null;
      setAt(null);
    };
    document.addEventListener('mouseover', over);
    document.addEventListener('keydown', off);
    document.addEventListener('scroll', off, true);
    // a click goes where the link does, unless it is on the card
    const down = (e: MouseEvent) => !card.current?.contains(e.target as Node) && off(e);
    document.addEventListener('mousedown', down);
    return () => {
      clearTimeout(timer);
      document.removeEventListener('mouseover', over);
      document.removeEventListener('keydown', off);
      document.removeEventListener('scroll', off, true);
      document.removeEventListener('mousedown', down);
    };
  }, []);
  if (!at) return null;
  const wide = Math.min(520, innerWidth - 32);
  const left = Math.max(16, Math.min(at.box.left, innerWidth - wide - 16));
  // under the link, or over it where there is more room
  const under = innerHeight - at.box.bottom > Math.min(420, at.box.top);
  const place = under ? { top: at.box.bottom + 6, maxHeight: innerHeight - at.box.bottom - 22 } : { bottom: innerHeight - at.box.top + 6, maxHeight: at.box.top - 22 };
  return (
    <div className="peek card" ref={card} style={{ left, width: wide, ...place, maxHeight: Math.min(420, place.maxHeight) }}>
      <header className="panel-head">
        <span className="id grow cut">{nameOf(at.to)}</span>
        <button type="button" className="btn small" onClick={() => { beside({ of: 'link', to: at.to }); setAt(null); }}><PanelRight size={13} /> Keep open</button>
        <Link className="btn small" to={at.to} onNavigate={() => setAt(null)}>Open <ArrowRight size={13} /></Link>
      </header>
      <div className="panel-body"><Peeked to={at.to} /></div>
    </div>
  );
}
