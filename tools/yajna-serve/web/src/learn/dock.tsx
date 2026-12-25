// What the learner writes in a lesson: the answer to the question that is open, a word to the teacher, and
// the line that says what the teacher is doing. What is being written is kept in this tab until it is sent.

import { useEffect, useState, type ReactNode } from 'react';
import { ArrowDown, MessageSquare, Send, X } from 'lucide-react';
import { ApiError, sendToLesson, writeId, type Block, type Lesson, type Teacher } from '../api';
import { Command, Field, WriteError } from '../parts';
import { Md, Option, shuffled } from './blocks';
import { Sure } from './slider';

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
export function useDraft<T extends object>(key: string, empty: T): [T, (d: Partial<T>) => void, () => void] {
  const [draft, setDraft] = useKept<T>(key, empty);
  return [draft, (d) => setDraft((old) => ({ ...old, ...d })), () => setDraft(empty)];
}

/** Send something, once: a try after a lost answer carries the same name. */
export function useSend(id: string, sent: (now: Lesson & { made?: string }) => void) {
  const [name, setName] = useState(writeId);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<unknown>(null);
  const send = async (action: string, body: Record<string, unknown>) => {
    setBusy(true);
    setError(null);
    try {
      const now = await sendToLesson(id, action, body, name);
      setName(writeId());
      sent(now);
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

const EMPTY = { pick: 0, text: '', thinking: '', confidence: -1 };

/** The open question: its options in an order of its own, the learner's thinking, how sure they are. */
function Question({ lesson, b }: { lesson: Lesson; b: Block }) {
  const [d, change, forget] = useDraft(`yajna-answer:${lesson.id}:${b.n}`, EMPTY);
  const { send, busy, error } = useSend(lesson.id, forget);
  const quiz = b.kind === 'quiz';
  const ready = quiz ? d.pick > 0 : d.pick > 0 || !!d.text.trim();
  const body = { pick: d.pick || undefined, text: d.text, thinking: d.thinking, confidence: d.confidence >= 0 ? d.confidence : undefined };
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
      <Field showLabel label="What you are thinking" placeholder={b.role === 'check' ? 'Think out loud, about the question or about what you just read' : 'Think out loud: the teacher goes by this more than by the answer'} rows={2} value={d.thinking} onChange={(thinking) => change({ thinking })} send={go} />
      {quiz && <Sure value={d.confidence} onChange={(confidence) => change({ confidence })} />}
      {b.role === 'probe' && <p className="hint">This finds out where to start, so you are told how you did when it is over, with the teacher's notes.</p>}
      <div className="line end">
        <WriteError error={error} />
        <button type="button" className="btn" disabled={busy} onClick={() => void send('answer', { to: b.n, dont_know: true, text: d.text, thinking: d.thinking })}>I don't know</button>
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

/** Anything else: "slower", "I know this already". */
function Note({ lesson, done }: { lesson: Lesson; done: () => void }) {
  const [d, change, forget] = useDraft(`yajna-note:${lesson.id}`, { text: '' });
  const { send, busy, error } = useSend(lesson.id, () => { forget(); done(); });
  const go = () => d.text.trim() && !busy && void send('note', { text: d.text });
  return (
    <>
      <fieldset className="plain note-box" disabled={busy}>
        <Field label="Say something to the teacher" placeholder="Slower. I know this already. Show me the test." value={d.text} onChange={(text) => change({ text })} send={go} enterSends autoFocus />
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

const titleOf = (b: Block) => (b.kind === 'plan' ? 'The plan' : b.role === 'check' ? 'Check your understanding' : b.role === 'predict' ? 'Before you read on' : 'A question for you');

/** The question that is open, where the lesson has got to. */
export function Open({ lesson, b }: { lesson: Lesson; b: Block }) {
  return (
    <section className="card pad question" id="open" aria-label={titleOf(b)}>
      <h2 className="section">{titleOf(b)}</h2>
      {b.kind === 'plan' ? <PlanQuestion key={b.n} lesson={lesson} b={b} /> : <Question key={b.n} lesson={lesson} b={b} />}
    </section>
  );
}

/** Whether `id` is on the screen. */
function useInSight(id: string, again: unknown): boolean {
  const [on, setOn] = useState(true);
  useEffect(() => {
    const el = document.getElementById(id);
    if (!el) return setOn(true);
    const look = new IntersectionObserver(([e]) => setOn(e.isIntersecting), { rootMargin: '0px 0px -80px 0px' });
    look.observe(el);
    return () => look.disconnect();
  }, [id, again]);
  return on;
}

/** The line at the foot of the screen: what the teacher is doing, the way to the question when it is out of
 * sight, and a word to the teacher. */
export function Foot({ lesson, canWrite }: { lesson: Lesson; canWrite: boolean }) {
  const [saying, setSaying] = useState(false);
  const open = lesson.blocks.find((b) => b.n === lesson.open);
  const inSight = useInSight('open', open?.n);
  if (!lesson.teacher) return null;
  const canSay = canWrite && lesson.teacher.state !== 'none';
  return (
    <div className="foot card" data-near={(open && inSight) || undefined}>
      <div className="foot-line">
        <TeacherLine lesson={lesson} t={lesson.teacher} canWrite={canWrite} />
        {open && !inSight && (
          <button type="button" className="btn small primary" onClick={() => document.getElementById('open')?.scrollIntoView({ block: 'start', behavior: 'smooth' })}>
            <ArrowDown size={13} /> The question
          </button>
        )}
        {canSay && (
          <button type="button" className="icon-btn" aria-expanded={saying} onClick={() => setSaying(!saying)} aria-label={saying ? 'Close' : 'Say something to the teacher'} title="Say something to the teacher">
            {saying ? <X size={17} /> : <MessageSquare size={17} />}
          </button>
        )}
      </div>
      {canSay && saying && <Note lesson={lesson} done={() => setSaying(false)} />}
      {!canWrite && open && <p className="hint">Answering from here is off: open the address yajna serve --review printed.</p>}
    </div>
  );
}
