// One lesson (ADR-0062): a document that grows as the teacher writes it, the plan beside it with where
// the lesson is, and at the foot the question that is open. The stream of the lesson says when there is
// more; only what is new is read.

import { useCallback, useEffect, useMemo, useRef, useState, useSyncExternalStore } from 'react';
import { useMutation } from '@tanstack/react-query';
import { Map as MapIcon, X } from 'lucide-react';
import { keys, queryClient, readUpTo, sendToLesson, useInfo, useLesson, type Block, type Lesson } from './api';
import { Blocks, labelOf } from './learn/blocks';
import { Dock, useKept, type Asking } from './learn/dock';
import { useLessonStream } from './live';
import { Head, Skeleton, States, WriteError } from './parts';
import { fileTo, Link } from './router';
import { Shell } from './Shell';
import { Chip, Html, Inline, PageLink } from './ui';

export function LessonView({ id }: { id: string }) {
  const { data, error, refetch } = useLesson(id);
  const l = data?.id === id ? data : undefined;
  useLessonStream(id, (s) => {
    if (s.id !== id) return;
    const has = queryClient.getQueryData<Lesson>(keys.lesson(id));
    if (!has) return;
    if (s.n > readUpTo(has) || (s.teacher === null) !== (has.teacher === null)) void refetch();
    else queryClient.setQueryData<Lesson>(keys.lesson(id), { ...has, teacher: s.teacher });
  });
  return (
    <Shell title={l?.asks ?? id} wide>
      <States of={l} error={error} retry={refetch} skeleton={<Skeleton of="page" />} missing={id}>
        {(l) => <Body l={l} />}
      </States>
    </Shell>
  );
}

function Body({ l }: { l: Lesson }) {
  const { data: info } = useInfo();
  const canWrite = !!info?.write;
  const [asking, setAsking] = useKept<Asking | null>(`yajna-asking:${l.id}`, null);
  const doc = useRef<HTMLDivElement>(null);
  const goal = useMemo(() => beyond(l.goal, l.asks), [l.goal, l.asks]);
  const ask = useCallback((b: Block) => setAsking({ on: b.n, quote: selectedIn(document.getElementById(`b${b.n}`)) }), []);
  return (
    <>
      <Head title={<Inline>{l.asks}</Inline>} crumbs={<><Link to="learn">Learn</Link> <span>/</span> <PageLink id={l.id} className="id" /></>}>
        <Chip is={l.stage} dot />
        {l.about.map((a) => <PageLink key={a} id={a} className="chip" />)}
        {l.sources.map((s) => (s.file ? <Link key={s.path} to={fileTo(s.file)} className="chip wraps">{s.path}</Link> : <span key={s.path} className="chip wraps">{s.path}</span>))}
      </Head>
      <div className={`lesson${l.plan ? ' with-plan' : ''}`}>
        <div className="lesson-doc" ref={doc}>
          {goal && <Html html={goal} className="prose goal" />}
          <Blocks lesson={l} ask={canWrite && l.teacher && l.teacher.state !== 'none' ? ask : undefined} />
          {l.stage === 'done' && <p className="hint">This lesson is done. What it established is on <PageLink id={l.id}>its page</PageLink>.</p>}
          {l.teacher && canWrite && <GiveUp l={l} />}
          <Dock lesson={l} asking={asking} setAsking={setAsking} canWrite={canWrite} />
        </div>
        {l.plan && <Plan l={l} />}
      </div>
      <Selected doc={doc} off={!canWrite || !l.teacher || l.teacher.state === 'none' || !!asking} ask={setAsking} />
    </>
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

/** Whether there is room for the plan beside the lesson; learn.css has the same width. */
const DESK = matchMedia('(min-width: 1100px)');
const useDesk = () => useSyncExternalStore((f) => (DESK.addEventListener('change', f), () => DESK.removeEventListener('change', f)), () => DESK.matches);

/** The words selected inside `el`, on one line. */
function selectedIn(el: Element | null): string {
  const s = document.getSelection();
  if (!el || !s || s.isCollapsed || !el.contains(s.anchorNode)) return '';
  return s.toString().trim().replace(/\s+/g, ' ').slice(0, 500);
}

/** While words of a teacher's block are selected, a button that asks about them. */
function Selected({ doc, off, ask }: { doc: React.RefObject<HTMLDivElement | null>; off: boolean; ask: (a: Asking) => void }) {
  const [on, setOn] = useState<Asking | null>(null);
  useEffect(() => {
    const look = () => {
      const node = document.getSelection()?.anchorNode;
      const el = (node instanceof Element ? node : node?.parentElement)?.closest('[data-n]') ?? null;
      const quote = el && doc.current?.contains(el) && el.querySelector('.ask') ? selectedIn(el) : '';
      setOn(quote ? { on: Number((el as HTMLElement).dataset.n), quote } : null);
    };
    document.addEventListener('selectionchange', look);
    return () => document.removeEventListener('selectionchange', look);
  }, [doc]);
  if (off || !on) return null;
  // the press must not take the selection away before it is read
  return <button type="button" className="btn primary ask-selected" onPointerDown={(e) => e.preventDefault()} onClick={() => ask(on)}>Ask about this</button>;
}

/** The map of the lesson, with where it is and has been: beside it on a desk, a sheet on a phone. */
function Plan({ l }: { l: Lesson }) {
  const [open, setOpen] = useState(false);
  const desk = useDesk();
  const plan = l.plan!;
  const html = useMemo(() => {
    const ahead = plan.nodes.filter((n) => n !== plan.on && !plan.been.includes(n));
    const marks = ['classDef on stroke-width:3px', 'classDef ahead opacity:0.55', plan.on && plan.nodes.includes(plan.on) && l.teacher && `class ${plan.on} on`, ahead.length && l.teacher && `class ${ahead.join(',')} ahead`];
    const source = `${plan.map}\n${marks.filter(Boolean).join('\n')}`;
    return `<pre><code class="language-mermaid">${source.replace(/&/g, '&amp;').replace(/</g, '&lt;')}</code></pre>`;
  }, [plan, l.teacher === null]);
  useEffect(() => {
    if (!open) return;
    const key = (e: KeyboardEvent) => e.key === 'Escape' && setOpen(false);
    document.addEventListener('keydown', key);
    return () => document.removeEventListener('keydown', key);
  }, [open]);
  return (
    <>
      <button type="button" className="btn plan-open" onClick={() => setOpen(true)} aria-expanded={open}><MapIcon size={14} /> {plan.on ? labelOf(l, plan.on) : 'The plan'}</button>
      <aside className={`plan card pad${open ? ' open' : ''}`} aria-label="The plan">
        <div className="line">
          <h2 className="section">The plan</h2>
          <button type="button" className="icon-btn plan-close" onClick={() => setOpen(false)} aria-label="Close the plan"><X size={18} /></button>
        </div>
        {plan.on && l.teacher && <p className="aside">Now on: {labelOf(l, plan.on)}</p>}
        {(desk || open) && <Html html={html} />}
      </aside>
      {open && <div className="plan-scrim" onClick={() => setOpen(false)} />}
    </>
  );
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
