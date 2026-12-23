// The foot of a lesson: the question that is open, a question of the learner's own, and the line that
// says what the teacher is doing. What is being written is kept in this tab until it is sent.

import { useEffect, useRef, useState, type ReactNode } from 'react';
import { ChevronDown, ChevronUp, Send, X } from 'lucide-react';
import { ApiError, sendToLesson, writeId, type Block, type Lesson, type Teacher } from '../api';
import { Command, Field, WriteError } from '../parts';
import { Md, Option, shuffled } from './blocks';

/** A value kept in this tab: a reload does not lose it. */
export function useKept<T>(key: string, empty: T): [T, (v: T | ((old: T) => T)) => void] {
  const [value, setValue] = useState<T>(() => {
    try {
      const kept = sessionStorage.getItem(key);
      return kept === null ? empty : (JSON.parse(kept) as T);
    } catch {
      return empty;
    }
  });
  const change = (v: T | ((old: T) => T)) =>
    setValue((old) => {
      const now = typeof v === 'function' ? (v as (old: T) => T)(old) : v;
      try {
        if (now === empty) sessionStorage.removeItem(key);
        else sessionStorage.setItem(key, JSON.stringify(now));
      } catch {
        // kept until the page is left
      }
      return now;
    });
  return [value, change];
}

/** What is being written, until it is sent. */
function useDraft<T extends object>(key: string, empty: T): [T, (d: Partial<T>) => void, () => void] {
  const [draft, setDraft] = useKept<T>(key, empty);
  return [draft, (d) => setDraft((old) => ({ ...old, ...d })), () => setDraft(empty)];
}

/** Send something, once: a try after a lost answer carries the same name. */
function useSend(id: string, sent: () => void) {
  const [name, setName] = useState(writeId);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<unknown>(null);
  const send = async (action: string, body: Record<string, unknown>) => {
    setBusy(true);
    setError(null);
    try {
      await sendToLesson(id, action, body, name);
      setName(writeId());
      sent();
    } catch (e) {
      // refused, nothing was written, and what is sent next is another write; one that got no answer may
      // have been, and is sent again by its name
      if (e instanceof ApiError && e.status) setName(writeId());
      setError(e);
    } finally {
      setBusy(false);
    }
  };
  return { send, busy, error };
}

const EMPTY = { pick: 0, text: '', thinking: '', reading: '', confidence: -1 };

/** The open question: its options in an order of its own, the learner's thinking, how sure they are. */
function Question({ lesson, b }: { lesson: Lesson; b: Block }) {
  const [d, change, forget] = useDraft(`yajna-answer:${lesson.id}:${b.n}`, EMPTY);
  const { send, busy, error } = useSend(lesson.id, forget);
  const quiz = b.kind === 'quiz';
  const ready = quiz ? d.pick > 0 : d.pick > 0 || !!d.text.trim();
  const body = { pick: d.pick || undefined, text: d.text, thinking: d.thinking, reading: d.reading, confidence: d.confidence >= 0 ? d.confidence : undefined };
  const go = () => ready && !busy && void send('answer', { to: b.n, ...body });
  return (
    <form onSubmit={(e) => { e.preventDefault(); go(); }}>
      {/* what is typed while it is on its way would be lost */}
      <fieldset className="plain stack wide" disabled={busy}>
      <Md b={b} of="question" />
      {b.options && (
        <fieldset className="options">
          <legend className="unseen">Your answer</legend>
          {shuffled(b).map((i) => (
            <label key={i} data-picked={d.pick === i || undefined}>
              <input type="radio" name={`b${b.n}`} checked={d.pick === i} onChange={() => change({ pick: i })} />
              <Option b={b} i={i - 1} />
            </label>
          ))}
        </fieldset>
      )}
      {!quiz && <Field showLabel label={b.options ? 'Or in your words' : 'Your answer'} rows={b.options ? 1 : 3} value={d.text} onChange={(text) => change({ text })} send={go} />}
      <Field showLabel label="What you are thinking" placeholder="Think out loud: the teacher goes by this more than by the answer" rows={2} value={d.thinking} onChange={(thinking) => change({ thinking })} send={go} />
      {b.role === 'check' && (
        <details open={!!d.reading || undefined}>
          <summary>What you were thinking while you read</summary>
          <Field label="What you were thinking while you read" rows={2} value={d.reading} onChange={(reading) => change({ reading })} send={go} />
        </details>
      )}
      {quiz && (
        <label className="sure">
          <span>How sure you are</span>
          <input type="range" min={0} max={100} step={5} value={d.confidence < 0 ? 50 : d.confidence} data-unset={d.confidence < 0 || undefined} onChange={(e) => change({ confidence: Number(e.target.value) })} onPointerUp={(e) => change({ confidence: Number(e.currentTarget.value) })} />
          <output>{d.confidence < 0 ? 'not said' : `${d.confidence}%`}</output>
        </label>
      )}
      <div className="line end">
        <WriteError error={error} />
        <button type="button" className="btn" disabled={busy} onClick={() => void send('answer', { to: b.n, dont_know: true, text: d.text, thinking: d.thinking, reading: d.reading })}>I don't know</button>
        <button type="submit" className="btn primary" disabled={!ready || busy}>Answer</button>
      </div>
      </fieldset>
    </form>
  );
}

/** Whether the plan fits: yes, or what it should change. */
function PlanQuestion({ lesson, b }: { lesson: Lesson; b: Block }) {
  const [d, change, forget] = useDraft(`yajna-answer:${lesson.id}:${b.n}`, { text: '' });
  const { send, busy, error } = useSend(lesson.id, forget);
  return (
    <fieldset className="plain stack wide" disabled={busy}>
      <b>Does this plan fit what you want to understand?</b>
      <Field label="What it should change" placeholder="What it should change, if it does not" rows={2} value={d.text} onChange={(text) => change({ text })} />
      <div className="line end">
        <WriteError error={error} />
        <button type="button" className="btn" disabled={!d.text.trim() || busy} onClick={() => void send('answer', { to: b.n, agree: false, text: d.text })}>Change it</button>
        <button type="button" className="btn primary" disabled={busy} onClick={() => void send('answer', { to: b.n, agree: true, text: d.text })}>It fits</button>
      </div>
    </fieldset>
  );
}

/** What is asked about: a block, and the words of it that were selected. */
export interface Asking {
  on: number;
  quote: string;
}

/** A question of the learner's own, about something shown. */
function Side({ lesson, asking, close }: { lesson: Lesson; asking: Asking; close: () => void }) {
  const [{ text }, change, forget] = useDraft(`yajna-side:${lesson.id}:${asking.on}:${asking.quote}`, { text: '' });
  const { send, busy, error } = useSend(lesson.id, () => { forget(); close(); });
  const go = () => text.trim() && !busy && void send('side', { on: asking.on, quote: asking.quote, text });
  return (
    <fieldset className="plain stack" disabled={busy}>
      <div className="line">
        <b className="grow">Ask about {asking.quote ? 'this' : 'what is shown'}</b>
        <button type="button" className="icon-btn" onClick={close} aria-label="Do not ask"><X size={16} /></button>
      </div>
      {asking.quote && <blockquote className="cut">{asking.quote}</blockquote>}
      <Field label="Your question" placeholder="Your question (⌘ or Ctrl with Enter sends)" rows={2} autoFocus value={text} onChange={(text) => change({ text })} send={go} />
      <div className="line end">
        <WriteError error={error} />
        <button type="button" className="btn primary" disabled={!text.trim() || busy} onClick={go}>Ask</button>
      </div>
    </fieldset>
  );
}

/** Anything else: "slower", "I know this already". */
function Note({ lesson }: { lesson: Lesson }) {
  const [d, change, forget] = useDraft(`yajna-note:${lesson.id}`, { text: '' });
  const { send, busy, error } = useSend(lesson.id, forget);
  const go = () => d.text.trim() && !busy && void send('note', { text: d.text });
  return (
    <>
      <fieldset className="plain note-box" disabled={busy}>
        <Field label="Say something to the teacher" placeholder="Slower. I know this already. Show me the test." value={d.text} onChange={(text) => change({ text })} send={go} enterSends />
        <button type="button" className="icon-btn" disabled={!d.text.trim() || busy} onClick={go} aria-label="Send"><Send size={16} /></button>
      </fieldset>
      <WriteError error={error} />
    </>
  );
}

/** What a tool would do, whole: what is allowed is all of it. A command as it is typed, then everything
 * else the tool was given; its `description` is the agent's word for it and says so. */
function wouldDo(input: string): string {
  try {
    const { command, ...rest } = JSON.parse(input) as Record<string, unknown>;
    const more = Object.entries(rest).map(([k, v]) => `${k}: ${typeof v === 'string' ? v : JSON.stringify(v, null, 1)}`);
    return [...(typeof command === 'string' ? [command] : command === undefined ? [] : [JSON.stringify(command)]), ...more].join('\n');
  } catch {
    return input;
  }
}

/** What the teacher is doing, and what to do when they are not there or ask for something. */
export function TeacherLine({ lesson, t, canWrite }: { lesson: Lesson; t: Teacher; canWrite: boolean }) {
  const { send, busy, error } = useSend(lesson.id, () => {});
  const hand = t.line !== null;
  const say: Record<Teacher['state'], ReactNode> = {
    none: hand ? 'No teacher yet. In an agent’s session in this notebook, run' : t.why ? 'No teacher' : 'No teacher yet',
    starting: 'A teacher is being started',
    writing: 'The teacher is writing',
    waiting: 'The teacher waits for you',
    asks: 'The teacher asks to be allowed',
    away: hand ? 'The teacher’s turn has ended. When you have answered, tell its session to run' : t.why ? 'The teacher is away, and is woken when it can be reached' : 'The teacher is away, and is woken when you answer',
    stopped: !hand ? 'The teacher stopped' : lesson.waits ? 'The teacher stopped. Tell its session to run' : 'The teacher has been quiet. If it stopped, tell its session to run',
  };
  const act = t.starts && canWrite && !hand && (t.state === 'none' ? 'Start one' : t.state === 'stopped' ? 'Nudge' : null);
  return (
    <div className="teacher" data-state={t.state} role="status">
      <span className="dot" />
      <span>{say[t.state]}</span>
      {t.line && <Command>{t.line}</Command>}
      {t.why && <span className="aside">{t.why}</span>}
      {act && <button type="button" className="btn small" disabled={busy} onClick={() => void send('teacher', {})}>{act}</button>}
      {t.held.map((h) => (
        <div key={h.id} className="held">
          <b>{h.tool}</b>
          <code className="grow">{wouldDo(h.input)}</code>
          {canWrite && (
            <>
              <button type="button" className="btn small" disabled={busy} onClick={() => void send('teacher', { request: h.id, allow: false })}>Deny</button>
              <button type="button" className="btn small" disabled={busy} onClick={() => void send('teacher', { request: h.id, allow: true })}>Allow</button>
            </>
          )}
        </div>
      ))}
      <WriteError error={error} />
    </div>
  );
}

export function Dock({ lesson, asking, setAsking, canWrite }: { lesson: Lesson; asking: Asking | null; setAsking: (a: Asking | null) => void; canWrite: boolean }) {
  const open = lesson.blocks.find((b) => b.n === lesson.open);
  // a check waits behind its button, so that nothing interrupts the reading; the rest arrives open
  const [said, setSaid] = useState<{ n?: number; shown: boolean } | null>(null);
  const shown = said && said.n === open?.n ? said.shown : open?.role !== 'check';
  const setShown = (shown: boolean) => setSaid({ n: open?.n, shown });
  const box = useRef<HTMLDivElement>(null);
  // on a phone what is opened is at the page's end, which may be out of sight
  const toEnd = () => requestAnimationFrame(() => box.current?.scrollIntoView({ block: 'nearest' }));
  useEffect(() => void (asking && toEnd()), [asking]);
  const title = open?.kind === 'plan' ? 'The plan' : open?.role === 'check' ? 'Check your understanding' : open?.role === 'predict' ? 'Before you read on' : 'A question for you';
  if (!lesson.teacher) return null;
  return (
    <div className="dock card" ref={box}>
      {canWrite && open && !asking && (
        <section className="question" aria-label={title}>
          <button type="button" className="dock-head" onClick={() => { setShown(!shown); if (!shown) toEnd(); }} aria-expanded={shown}>
            <b className="grow">{title}</b>
            {shown ? <ChevronDown size={16} /> : <ChevronUp size={16} />}
          </button>
          {shown && <div className="dock-body">{open.kind === 'plan' ? <PlanQuestion key={open.n} lesson={lesson} b={open} /> : <Question key={open.n} lesson={lesson} b={open} />}</div>}
        </section>
      )}
      {canWrite && asking && <div className="dock-body"><Side key={`${asking.on}${asking.quote}`} lesson={lesson} asking={asking} close={() => setAsking(null)} /></div>}
      <div className="dock-foot">
        <TeacherLine lesson={lesson} t={lesson.teacher} canWrite={canWrite} />
        {canWrite && !asking && lesson.teacher.state !== 'none' && <Note lesson={lesson} />}
        {!canWrite && open && <p className="hint">Answering from here is off: open the address yajna serve --review printed.</p>}
      </div>
    </div>
  );
}
