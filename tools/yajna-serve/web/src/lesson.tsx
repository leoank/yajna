// One lesson (ADR-0062): a document that grows as the teacher writes it, a part for each station of its plan, the
// question that is open where the lesson has got to, and the plan beside it. What is behind is folded. The
// stream of the lesson says when there is more; only what is new is read.

import { useCallback, useEffect, useMemo, useRef, useState, type MouseEvent } from 'react';
import { useMutation } from '@tanstack/react-query';
import { ChevronRight, Map as MapIcon } from 'lucide-react';
import { keys, queryClient, readUpTo, sendToLesson, useInfo, useLesson, type Block, type Lesson } from './api';
import { answerTo, Blocks, drawn, labelOf, Verdict } from './learn/blocks';
import { Foot, Open } from './learn/dock';
import { goTo, Plan } from './learn/plan';
import { useLessonStream } from './live';
import { beside, useBeside } from './panel';
import { Head, Skeleton, States, WriteError } from './parts';
import { peekOn } from './peek';
import { fileTo, Link } from './router';
import { Shell } from './Shell';
import { Chip, Html, Inline, PageLink } from './ui';

export function LessonView({ id }: { id: string }) {
  const { data, error, refetch } = useLesson(id);
  const l = data?.id === id ? data : undefined;
  useLessonStream(id, (s) => {
    const has = queryClient.getQueryData<Lesson>(keys.lesson(s.id));
    if (!has) return;
    const beside = has.tangents.reduce((n, t) => n + t.n + 1, 0);
    if (s.n > readUpTo(has) || (s.id === id && s.beside !== beside) || (s.teacher === null) !== (has.teacher === null)) void queryClient.invalidateQueries({ queryKey: keys.lesson(s.id) });
    else queryClient.setQueryData<Lesson>(keys.lesson(s.id), { ...has, teacher: s.teacher });
  });
  return (
    <Shell title={l?.asks ?? id} wide>
      <States of={l} error={error} retry={refetch} skeleton={<Skeleton of="page" />} missing={id}>
        {(l) => <Body l={l} />}
      </States>
    </Shell>
  );
}

/** A stretch of the lesson on one station, or before the first and after the last. */
interface Part {
  key: string;
  node?: string;
  title: string | null;
  blocks: Block[];
}
function partsOf(l: Lesson): Part[] {
  const out: Part[] = [];
  let taught = false;
  for (const b of drawn(l)) {
    const last = out.at(-1);
    const ends = ['done', 'abandon'].includes(b.kind);
    taught ||= !!b.node;
    if (last && !ends && (!b.node || b.node === last.node)) last.blocks.push(b);
    else out.push({ key: `${out.length}`, node: b.node, title: ends ? null : b.node ? labelOf(l, b.node) : taught ? 'Then' : 'Where you start', blocks: [b] });
  }
  return out;
}

function Body({ l }: { l: Lesson }) {
  const { data: info } = useInfo();
  const canWrite = !!info?.write;
  const doc = useRef<HTMLDivElement>(null);
  const goal = useMemo(() => beyond(l.goal, l.asks), [l.goal, l.asks]);
  const parts = useMemo(() => partsOf(l), [l]);
  const openOne = l.blocks.find((b) => b.n === l.open);
  const ask = useCallback((b: Block) => beside({ of: 'ask', lesson: l.id, on: b.n, quote: selectedIn(document.getElementById(`b${b.n}`)) }), [l.id]);

  // where the reader left off: the first thing said since they last spoke, else what is open
  const since = useMemo(() => {
    const mine = l.blocks.filter((b) => !b.by.startsWith('agent:')).at(-1)?.n ?? 0;
    return drawn(l).find((b) => b.n > mine && b.n !== l.open)?.n;
  }, []);
  const [folded, setFolded] = useState<Record<string, boolean>>(() => {
    const at = parts.findIndex((p) => p.blocks.some((b) => b.n === since));
    const from = at < 0 ? parts.length - 1 : at;
    return Object.fromEntries(parts.slice(0, Math.max(0, from)).map((p) => [p.key, true]));
  });
  useEffect(() => {
    if (!l.teacher || !l.blocks.some((b) => b.kind === 'answer')) return;
    // the part is unfolded, and its diagrams take their room, a moment after it is drawn
    const go = () => document.getElementById(since ? `b${since}` : 'open')?.scrollIntoView({ block: 'start' });
    go();
    const t = setTimeout(go, 400);
    const stop = () => clearTimeout(t);
    addEventListener('wheel', stop, { once: true });
    addEventListener('touchstart', stop, { once: true });
    return () => { stop(); removeEventListener('wheel', stop); removeEventListener('touchstart', stop); };
  }, []);
  useEffect(() => {
    const show = (p: Part | undefined, id: string) => {
      if (p) setFolded((f) => ({ ...f, [p.key]: false }));
      requestAnimationFrame(() => document.getElementById(id)?.scrollIntoView({ block: 'start', behavior: 'smooth' }));
    };
    const station = (e: Event) => {
      const p = parts.filter((p) => p.node === (e as CustomEvent<string>).detail).at(-1);
      if (p) show(p, `part-${p.key}`);
    };
    const block = (e: Event) => {
      const n = (e as CustomEvent<number>).detail;
      const p = parts.find((p) => p.blocks.some((b) => b.n === n));
      // one of the first questions is told with the assessment, and an open one is at the end
      show(p ?? parts[0], p ? `b${n}` : n === l.open ? 'open' : `part-${parts[0]?.key}`);
    };
    addEventListener('yajna-station', station);
    addEventListener('yajna-block', block);
    return () => { removeEventListener('yajna-station', station); removeEventListener('yajna-block', block); };
  }, [parts, l.open]);

  // a tangent is talked in, and has none of its own
  const canAsk = canWrite && !l.parent && l.stage !== 'abandoned' && l.stage !== 'waiting';
  return (
    <div className="lesson">
      <Head title={<Inline>{l.asks}</Inline>} crumbs={<><Link to="learn">Learn</Link> <span>/</span> {l.parent && <><Link to={`learn/${l.parent}`}>its lesson</Link> <span>/</span> </>}<PageLink id={l.id} className="id" /></>}>
        <Chip is={l.stage} dot />
        {l.about.map((a) => <PageLink key={a} id={a} className="chip" />)}
        {l.sources.map((s) => (s.file ? <Link key={s.path} to={fileTo(s.file)} className="chip wraps">{s.path}</Link> : <span key={s.path} className="chip wraps">{s.path}</span>))}
        {l.plan && <button type="button" className="btn small plan-open" onClick={() => beside({ of: 'plan', lesson: l.id })}><MapIcon size={13} /> The plan</button>}
        {l.teacher && canWrite && <GiveUp l={l} />}
      </Head>
      <div className="lesson-body">
        <div className="lesson-doc" ref={doc} onClickCapture={(e: MouseEvent) => void peekOn(e)}>
          {goal && <Html html={goal} className="prose goal" />}
          {parts.map((p) => (
            <PartView key={p.key} p={p} l={l} folded={!!folded[p.key]} fold={(v) => setFolded((f) => ({ ...f, [p.key]: v }))}>
              <Blocks blocks={p.blocks} lesson={l} ask={canAsk ? ask : undefined} />
            </PartView>
          ))}
          {l.stage === 'done' && <p className="hint">This lesson is done. What it established is on <PageLink id={l.id}>its page</PageLink>.</p>}
          {openOne && canWrite && <Open lesson={l} b={openOne} />}
          {openOne && !canWrite && openOne.kind !== 'plan' && <div className="card pad question" id="open"><Html html={(openOne.html.question as string) ?? ''} /></div>}
          <Foot lesson={l} canWrite={canWrite} />
        </div>
        {l.plan && <aside className="plan card pad" aria-label="The plan"><h2 className="section">The plan</h2><Plan l={l} go={goTo} /></aside>}
      </div>
      <Selected doc={doc} off={!canAsk} lesson={l.id} />
    </div>
  );
}

/** A part under its heading, which folds it. The heading says how its questions went. */
function PartView({ p, l, folded, fold, children }: { p: Part; l: Lesson; folded: boolean; fold: (v: boolean) => void; children: React.ReactNode }) {
  if (!p.title) return <section className="part">{children}</section>;
  const graded = p.blocks.flatMap((b) => {
    const a = answerTo(l, b.n);
    return a?.correct === undefined ? [] : [{ n: b.n, right: a.correct }];
  });
  return (
    <section className="part" id={`part-${p.key}`}>
      <button type="button" className="part-head" aria-expanded={!folded} onClick={() => fold(!folded)}>
        <ChevronRight size={15} className="twist" />
        <span className="grow">{p.title}</span>
        {graded.map((g) => <Verdict key={g.n} is={g.right ? 'right' : 'wrong'} />)}
      </button>
      {!folded && children}
    </section>
  );
}

/** What a goal says beyond the lesson's own line, which is the title over it. */
function beyond(html: string, asks: string): string {
  const t = document.createElement('template');
  t.innerHTML = html;
  const first = t.content.firstElementChild;
  if (first?.textContent?.trim().replace(/\s+/g, ' ') === asks) first.remove();
  return t.innerHTML.trim();
}

/** The words selected inside `el`, on one line. */
function selectedIn(el: Element | null): string {
  const s = document.getSelection();
  if (!el || !s || s.isCollapsed || !el.contains(s.anchorNode)) return '';
  return s.toString().trim().replace(/\s+/g, ' ').slice(0, 500);
}

/** While words of a teacher's block are selected, a button under them that asks about them. */
function Selected({ doc, off, lesson }: { doc: React.RefObject<HTMLDivElement | null>; off: boolean; lesson: string }) {
  const [on, setOn] = useState<{ on: number; quote: string; top: number; left: number } | null>(null);
  const asking = useBeside().at(-1)?.of === 'ask';
  useEffect(() => {
    const look = () => {
      const s = document.getSelection();
      const node = s?.anchorNode;
      const el = (node instanceof Element ? node : node?.parentElement)?.closest('[data-n]') ?? null;
      const quote = el && doc.current?.contains(el) && el.querySelector('.ask') ? selectedIn(el) : '';
      const box = quote && s?.rangeCount ? s.getRangeAt(0).getBoundingClientRect() : null;
      setOn(box ? { on: Number((el as HTMLElement).dataset.n), quote, top: Math.min(box.bottom + 8, innerHeight - 100), left: Math.max(8, Math.min(box.left, innerWidth - 150)) } : null);
    };
    document.addEventListener('selectionchange', look);
    document.addEventListener('scroll', look, { passive: true });
    return () => { document.removeEventListener('selectionchange', look); document.removeEventListener('scroll', look); };
  }, [doc]);
  if (off || !on || asking) return null;
  const { top, left, ...what } = on;
  // the press must not take the selection away before it is read
  return <button type="button" className="btn primary ask-selected" style={{ top, left }} onPointerDown={(e) => e.preventDefault()} onClick={() => { beside({ of: 'ask', lesson, ...what }); document.getSelection()?.removeAllRanges(); }}>Ask about this</button>;
}

/** Give the lesson up, asked twice. */
function GiveUp({ l }: { l: Lesson }) {
  const [sure, setSure] = useState(false);
  const give = useMutation({
    mutationFn: () => sendToLesson(l.id, 'abandon', { version: l.version }),
    onError: () => void queryClient.invalidateQueries({ queryKey: keys.lesson(l.id) }),
  });
  return (
    <div className="line give-up">
      {sure ? (
        <>
          <span className="aside">What was said stays; the lesson cannot be taken up again.</span>
          <button type="button" className="btn small" onClick={() => setSure(false)}>Keep it</button>
          <button type="button" className="btn small" disabled={give.isPending} onClick={() => give.mutate()}>Give it up</button>
        </>
      ) : (
        <button type="button" className="linkish" onClick={() => setSure(true)}>Give this lesson up</button>
      )}
      <WriteError error={give.error} />
    </div>
  );
}
