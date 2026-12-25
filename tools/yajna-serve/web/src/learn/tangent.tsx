// A tangent beside its lesson (ADR-0065): what the learner went off to ask, talked about with a teacher of its
// own while the lesson stays where it was. And the box that begins one.

import { useEffect, useLayoutEffect, useRef } from 'react';
import { GitBranch, Send } from 'lucide-react';
import { keys, queryClient, readUpTo, useInfo, useLesson, type Block, type Lesson } from '../api';
import { useLessonStream } from '../live';
import { beside, closeBeside, Panel } from '../panel';
import { Field, Skeleton, States, WriteError } from '../parts';
import { peekOn } from '../peek';
import { PageLink } from '../ui';
import { answerTo, Blocks, labelOf, Md, Option, readTangent } from './blocks';
import { TeacherLine, useDraft, useSend } from './dock';

/** Ask about something shown: go off on a tangent, or have it answered where it stands. */
export function Ask({ lesson, on, quote }: { lesson: string; on: number; quote: string }) {
  const { data: l } = useLesson(lesson);
  const [{ text }, change, forget] = useDraft(`yajna-side:${lesson}:${on}:${quote}`, { text: '' });
  const side = useSend(lesson, () => { forget(); closeBeside(); });
  const off = useSend(lesson, (now) => { forget(); now.made ? beside({ of: 'tangent', lesson, id: now.made }) : closeBeside(); });
  const busy = side.busy || off.busy;
  const ready = !!text.trim() && !busy;
  const body = { on, quote: quote || undefined, text };
  const goOff = () => ready && void off.send('tangent', body);
  return (
    <Panel title={<b>Ask about {quote ? 'this' : 'what is shown'}</b>}>
      <div className="panel-body stack wide">
        {quote && <blockquote>{quote}</blockquote>}
        <fieldset className="plain stack wide" disabled={busy}>
          <Field label="Your question" placeholder="What are you wondering?" rows={4} autoFocus value={text} onChange={(text) => change({ text })} send={goOff} />
          <button type="button" className="btn primary" disabled={!ready} onClick={goOff}><GitBranch size={14} /> Go off on a tangent</button>
          <p className="hint">A teacher who knows this lesson so far talks it through with you here. The lesson stays where it is.</p>
          {l?.teacher && l.teacher.state !== 'none' && (
            <>
              <button type="button" className="btn" disabled={!ready} onClick={() => ready && void side.send('side', body)}>Have it answered in the lesson</button>
              <p className="hint">For a word that needs a sentence: the lesson's teacher answers once, under what you asked about.</p>
            </>
          )}
        </fieldset>
        <WriteError error={off.error ?? side.error} />
      </div>
    </Panel>
  );
}

export function TangentPanel({ id, lesson }: { id: string; lesson: string }) {
  const { data, error, refetch } = useLesson(id);
  const l = data?.id === id ? data : undefined;
  useLessonStream(id, (s) => {
    const has = queryClient.getQueryData<Lesson>(keys.lesson(id));
    if (s.id !== id || !has) return;
    if (s.n > readUpTo(has) || (s.teacher === null) !== (has.teacher === null)) void refetch();
    else queryClient.setQueryData<Lesson>(keys.lesson(id), { ...has, teacher: s.teacher });
  });
  return (
    <Panel title={<span className="line"><GitBranch size={14} className="muted" /><b className="grow cut">{l?.asks ?? 'A tangent'}</b></span>} action={l && <PutOn l={l} lesson={lesson} />}>
      <States of={l} error={error} retry={refetch} skeleton={<div className="panel-body"><Skeleton of="text" /></div>} missing={id}>
        {(l) => <Talk l={l} lesson={lesson} />}
      </States>
    </Panel>
  );
}

/** Put the tangent on the lesson's plan, when its teacher did not. */
function PutOn({ l, lesson }: { l: Lesson; lesson: string }) {
  const { data: info } = useInfo();
  const { data: of } = useLesson(lesson);
  const { send, busy, error } = useSend(l.id, () => void queryClient.invalidateQueries({ queryKey: keys.lesson(lesson) }));
  const t = of?.tangents.find((t) => t.id === l.id);
  if (!t || !of?.plan) return null;
  if (t.label) return <span className="chip" data-is="done" title={`On the plan as “${t.label}”`}>on the plan</span>;
  if (!info?.write || !l.blocks.some((b) => b.by.startsWith('agent:'))) return null;
  return <><button type="button" className="btn small" disabled={busy} onClick={() => void send('link', {})}>Put it on the plan</button><WriteError error={error} /></>;
}

function Talk({ l, lesson }: { l: Lesson; lesson: string }) {
  const { data: info } = useInfo();
  const { data: of } = useLesson(lesson);
  const end = useRef<HTMLDivElement>(null);
  const last = l.blocks.at(-1);
  // what was just said is read from its start, and what the learner said stays at the foot
  useLayoutEffect(() => {
    if (!last) return;
    const mine = !last.by.startsWith('agent:');
    const at = mine ? end.current : document.getElementById(`t${last.n}`);
    at?.scrollIntoView({ block: mine ? 'end' : 'nearest' });
  }, [last?.n]);
  useEffect(() => {
    readTangent(l.id, last?.n ?? 0);
  }, [l.id, last?.n]);
  const from = of?.blocks.find((b) => b.n === l.on);
  const go = () => from && document.getElementById(`b${from.n}`)?.scrollIntoView({ block: 'center', behavior: 'smooth' });
  return (
    <>
      <div className="panel-body talk" onClickCapture={(e) => peekOn(e, true)}>
        <p className="aside">From <button type="button" className="linkish" onClick={go}>{from?.node && of ? labelOf(of, from.node) : 'the lesson'}</button> · <PageLink id={l.id} className="id" /></p>
        {l.blocks.map((b) => <Said key={b.n} b={b} l={l} canWrite={!!info?.write} />)}
        <div ref={end} />
      </div>
      <footer className="panel-foot">
        {l.teacher && <TeacherLine lesson={l} t={l.teacher} canWrite={!!info?.write} />}
        {l.teacher && info?.write && <Compose l={l} />}
      </footer>
    </>
  );
}

function Said({ b, l, canWrite }: { b: Block; l: Lesson; canWrite: boolean }) {
  const { send, busy, error } = useSend(l.id, () => {});
  if (b.kind === 'note')
    return (
      <div className="turn mine-turn">
        {b.quote && <blockquote>{b.quote}</blockquote>}
        <p className="said mine">{b.text}</p>
      </div>
    );
  if (b.kind === 'answer') {
    const asked = l.blocks.find((q) => q.n === b.to);
    return <div className="turn mine-turn"><p className="said mine">{b.text ?? (b.pick ? asked?.options?.[b.pick - 1] : "I don't know")}</p></div>;
  }
  if (b.kind === 'ask')
    return (
      <div className="turn stack" id={`t${b.n}`}>
        <Md b={b} of="question" />
        {b.options && (
          <div className="offs">
            {b.options.map((_, i) => (
              <button key={i} type="button" className="btn pick" aria-pressed={answerTo(l, b.n)?.pick === i + 1} disabled={busy || !canWrite || b.n !== l.open} onClick={() => void send('answer', { to: b.n, pick: i + 1 })}><Option b={b} i={i} /></button>
            ))}
          </div>
        )}
        <WriteError error={error} />
      </div>
    );
  return <div className="turn" id={`t${b.n}`}><Blocks blocks={[b]} lesson={l} /></div>;
}

/** The learner's next word in it. */
function Compose({ l }: { l: Lesson }) {
  const [d, change, forget] = useDraft(`yajna-note:${l.id}`, { text: '' });
  const { send, busy, error } = useSend(l.id, forget);
  const go = () => d.text.trim() && !busy && void send('note', { text: d.text });
  return (
    <>
      <fieldset className="plain note-box" disabled={busy}>
        <Field label="Go on asking" placeholder="Go on asking" rows={2} enterSends value={d.text} onChange={(text) => change({ text })} send={go} />
        <button type="button" className="icon-btn" disabled={!d.text.trim() || busy} onClick={go} aria-label="Send"><Send size={17} /></button>
      </fieldset>
      <WriteError error={error} />
    </>
  );
}
