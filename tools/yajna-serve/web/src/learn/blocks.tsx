// What was said in a lesson, a block at a time (ADR-0062): one renderer a kind, from one table. A kind
// nobody drew here shows its text. A question is drawn with its answer, a reply with what it answers,
// so those of the learner's blocks that belong to another are not drawn on their own.

import { lazy, Suspense, type ReactNode } from 'react';
import { ArrowRight, Check, CornerDownRight, GitBranch, MessageCircleQuestion, X } from 'lucide-react';
import type { Block, Lesson, Tangent } from '../api';
import { beside } from '../panel';
import { fileTo, Link } from '../router';
import { keep, kept } from '../theme';
import { Html } from '../ui';

const Quote = lazy(() => import('../code').then((m) => ({ default: m.Quote })));

/** What a block needs of the lesson around it. */
export interface Around {
  lesson: Lesson;
  /** ask about a block, or the words of it that are selected */
  ask?: (b: Block) => void;
}

export const isQuestion = (b: Block) => ['ask', 'quiz', 'recall'].includes(b.kind);
export const answerTo = (l: Lesson, n: number) => l.blocks.find((b) => b.kind === 'answer' && b.to === n);

/** One of a block's texts, rendered by the server. */
export function Md({ b, of = 'text', className }: { b: Block; of?: string; className?: string }) {
  const html = b.html[of];
  return typeof html === 'string' ? <Html html={html} className={className} /> : null;
}

/** An option of a question: a line of markdown. */
export const Option = ({ b, i }: { b: Block; i: number }) => <Html className="option-text" html={(b.html.options as string[] | undefined)?.[i] ?? ''} />;

/** The options in an order of the block's own, the same on every device: their numbers, from 1. */
export function shuffled(b: Block): number[] {
  const order = (b.options ?? []).map((_, i) => i + 1);
  let seed = (b.n * 2654435761) >>> 0;
  for (let i = order.length - 1; i > 0; i--) {
    seed = (Math.imul(seed, 1103515245) + 12345) >>> 0;
    const j = (seed >>> 16) % (i + 1);
    [order[i], order[j]] = [order[j], order[i]];
  }
  return order;
}

/** What the learner was thinking, folded: the teacher reads it, they need not again. */
function Thinking({ a }: { a: Block }) {
  if (!a.thinking && !a.reading && a.confidence === undefined) return null;
  return (
    <details className="thinking">
      <summary>What you were thinking{a.confidence !== undefined && `, ${a.confidence}% sure`}</summary>
      {a.thinking && <p className="said">{a.thinking}</p>}
      {a.reading && <p className="said"><b>While reading:</b> {a.reading}</p>}
    </details>
  );
}

/** A question that was answered: what was picked or said, and, once it gives nothing away, whether it
 * was right and what the teacher had committed to. */
export function Answered({ b, around }: { b: Block; around: Around }) {
  const a = answerTo(around.lesson, b.n);
  if (!a) return null;
  const told = b.html.explanation !== undefined || b.html.answer !== undefined;
  const verdict = a.correct === undefined ? null : a.correct;
  return (
    <div className="card pad stack answered" data-verdict={verdict === null ? undefined : verdict ? 'right' : 'wrong'}>
      <Md b={b} of="question" />
      {b.options && (
        <ul className="options">
          {shuffled(b).map((i) => (
            <li key={i} data-picked={a.pick === i || undefined} data-right={(told && b.answer === i) || undefined}>
              <span className="mark">{told && b.answer === i ? <Check size={14} aria-label="The right one" /> : a.pick === i && verdict === false ? <X size={14} aria-label="Wrong" /> : null}</span>
              <Option b={b} i={i - 1} />
              {a.pick === i && <span className="aside">yours</span>}
            </li>
          ))}
        </ul>
      )}
      {a.dont_know && <p className="said mine">I don't know</p>}
      {a.text && <p className="said mine">{a.text}</p>}
      {verdict !== null && <b className="verdict">{verdict ? 'Right.' : 'Wrong.'}</b>}
      <Md b={b} of="explanation" />
      {b.kind === 'recall' && b.html.answer !== undefined && (
        <div>
          <div className="aside">What the teacher had answered</div>
          <Md b={b} of="answer" />
        </div>
      )}
      {b.role === 'probe' && !told && <p className="hint">You see how you did when these first questions are over.</p>}
      <Thinking a={a} />
    </div>
  );
}

function Walk({ b }: { b: Block }) {
  const from = Number((b.lines ?? '1').split('-')[0]);
  return (
    <div className="walk">
      <figure className="card">
        <figcaption className="line">
          <code className="grow">{b.path}:{b.lines}</code>
          {b.changed && <span className="chip need" title="The file no longer has these lines">changed since</span>}
          {b.file && <Link className="btn small" to={fileTo(b.file)}>Open file <ArrowRight size={13} /></Link>}
        </figcaption>
        <Suspense fallback={<pre className="lines">{b.quote}</pre>}>
          <Quote text={b.quote ?? ''} path={b.path ?? ''} from={from} />
        </Suspense>
      </figure>
      <Md b={b} />
    </div>
  );
}

const KINDS: Record<string, (b: Block, around: Around) => ReactNode> = {
  say: (b) => <Md b={b} />,
  walk: (b) => <Walk b={b} />,
  ask: (b, around) => <Answered b={b} around={around} />,
  quiz: (b, around) => <Answered b={b} around={around} />,
  recall: (b, around) => <Answered b={b} around={around} />,
  assess: (b, around) => (
    <>
      <Recap around={around} />
      <section className="card pad">
        <h2 className="section">Where you start</h2>
        <Md b={b} of="goal" className="prose goal" />
        <Md b={b} />
      </section>
    </>
  ),
  plan: (b, { lesson }) => (
    <section className="card pad">
      <h2 className="section">{lesson.blocks.some((x) => x.kind === 'plan' && x.n < b.n) ? 'The plan, changed' : 'The plan'}</h2>
      <Md b={b} of="approach" />
      {(() => {
        const a = answerTo(lesson, b.n);
        return a && !a.agree ? <p className="said mine">{a.text}</p> : null;
      })()}
    </section>
  ),
  claim: (b) =>
    b.also ? null : (
      <div className="claim">
        <span className="chip" data-is="done"><Check size={12} /> {b.id}</span>
        <Md b={b} of="statement" />
      </div>
    ),
  done: (b) => (
    <section className="card pad">
      <h2 className="section">What you hold now</h2>
      <Md b={b} of="summary" />
      {!!(b.html.open as string[] | undefined)?.length && (
        <>
          <h3>Left open</h3>
          <ul>{(b.html.open as string[]).map((o, i) => <li key={i}><Html html={o} className="" /></li>)}</ul>
        </>
      )}
    </section>
  ),
  note: (b) => <p className="said mine">{b.text}</p>,
  abandon: (b) => <p className="said mine">{b.text || 'You gave this lesson up.'}</p>,
};

/** The probe's questions, told together when it is over: until then an answer would have taught. */
export const probed = (l: Lesson) => (l.blocks.some((b) => b.kind === 'assess') ? l.blocks.filter((b) => b.role === 'probe' && answerTo(l, b.n)) : []);
function Recap({ around }: { around: Around }) {
  const all = probed(around.lesson);
  if (!all.length) return null;
  const right = all.filter((b) => answerTo(around.lesson, b.n)?.correct).length;
  return (
    <section className="card recap">
      <div className="section-head pad"><h2 className="section">How the first questions went</h2><span className="aside">{right} of {all.length} right</span></div>
      {all.map((b) => {
        const a = answerTo(around.lesson, b.n)!;
        const is = a.correct ? 'right' : a.dont_know ? 'unknown' : a.correct === false ? 'wrong' : 'said';
        return (
          <details key={b.n} data-verdict={is} open={is !== 'right'}>
            <summary className="row">
              <Verdict is={is} />
              <span className="grow cut">{plain(b)}</span>
              <span className="aside">{{ right: 'right', wrong: 'wrong', unknown: 'you did not know', said: 'answered' }[is]}</span>
            </summary>
            <Answered b={b} around={around} />
          </details>
        );
      })}
    </section>
  );
}
export const Verdict = ({ is }: { is: 'right' | 'wrong' | 'unknown' | 'said' }) => <span className="verdict-dot" data-is={is}>{is === 'right' ? <Check size={11} /> : is === 'wrong' ? <X size={11} /> : null}</span>;
/** A question's last line as text: the lines before it set the scene. */
function plain(b: Block): string {
  const t = document.createElement('template');
  t.innerHTML = (b.html.question as string | undefined) ?? '';
  return [...t.content.children].at(-1)?.textContent ?? '';
}

/** Whether something was said in a tangent since it was last looked at here. */
const READ = (id: string) => `yajna-read:${id}`;
export const readTangent = (id: string, n: number) => keep(READ(id), String(n));
export const isNews = (t: Tangent) => t.waits && t.n > Number(kept(READ(t.id)) ?? 0);

/** The way into a tangent, where it went off. */
export function TangentLink({ t, lesson }: { t: Tangent; lesson: Lesson }) {
  return (
    <button type="button" className="tangent-link" data-news={isNews(t) || undefined} onClick={() => beside({ of: 'tangent', lesson: lesson.id, id: t.id })}>
      <GitBranch size={14} />
      <span className="grow cut">{t.label ?? t.asks}</span>
      {isNews(t) && <span className="chip" data-is="open">answered</span>}
    </button>
  );
}

/** What the learner asked or said beside a block, and what the teacher answered. */
function Beside({ b, lesson }: { b: Block; lesson: Lesson }) {
  const replies = lesson.blocks.filter((r) => r.kind === 'reply' && r.to === b.n);
  return (
    <div className="beside">
      {b.kind === 'side' && (
        <>
          {b.quote && <blockquote>{b.quote}</blockquote>}
          <p className="said mine">{b.text}</p>
        </>
      )}
      {replies.map((r) => (
        <div key={r.n} className="reply"><CornerDownRight size={14} className="muted" /><Md b={r} /></div>
      ))}
      {b.kind === 'side' && !replies.length && !['done', 'abandoned'].includes(lesson.stage) && <p className="hint">The teacher has it.</p>}
    </div>
  );
}

/** What the plan calls a station: its label in the map, else its name. */
export function labelOf(l: Lesson, node: string): string {
  const id = node.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
  const m = new RegExp(`(?:^|[^\\w-])${id}\\s*[\\[({]+"?([^"\\])}]+)`, 'm').exec(l.plan?.map ?? '');
  return m?.[1].trim() ?? node;
}

/** Whether a block is drawn where it stands: an answer and a reply are drawn with what they answer, the probe's
 * questions with the assessment, a tangent with what it went off from, the open question at the end. */
const own = (b: Block, l: Lesson) => !['answer', 'side', 'reply', 'tangent'].includes(b.kind) && b.n !== l.open && !(b.kind === 'claim' && b.also);

/** The blocks that are drawn on their own, in order. */
export function drawn(l: Lesson): Block[] {
  const told = new Set(probed(l).map((b) => b.n));
  return l.blocks.filter((b) => !told.has(b.n) && (own(b, l) || (b.kind === 'plan' && b.n === l.open)));
}

/** Some of a lesson's blocks, each with what was asked beside it. */
export function Blocks({ blocks, lesson, ask, apart }: Around & { blocks: Block[]; apart?: boolean }) {
  return (
    <>
      {blocks.map((b) => {
        const draw = KINDS[b.kind] ?? ((x: Block) => <Md b={x} />);
        const asked = lesson.blocks.filter((s) => s.kind === 'side' && s.on === b.n);
        const off = (lesson.tangents ?? []).filter((t) => t.on === b.n);
        // what can be asked about is what a teacher showed
        const canAsk = ask && b.by.startsWith('agent:') && b.kind !== 'claim';
        return (
          <article key={b.n} className="block" data-kind={b.kind} data-n={b.n} id={apart ? undefined : `b${b.n}`}>
            {draw(b, { lesson, ask })}
            {b.kind === 'note' && <Beside b={b} lesson={lesson} />}
            {asked.map((s) => <Beside key={s.n} b={s} lesson={lesson} />)}
            {off.length > 0 && <div className="offs">{off.map((t) => <TangentLink key={t.id} t={t} lesson={lesson} />)}</div>}
            {canAsk && (
              <button type="button" className="icon-btn ask" onClick={() => ask(b)} aria-label="Ask about this" title="Ask about this, or select words of it first">
                <MessageCircleQuestion size={16} />
              </button>
            )}
          </article>
        );
      })}
    </>
  );
}
