// A review in the app (docs/review.md 7.2, ADR-0041): its overview with the summary, the
// verdict and every thread; its changed files, what changed since the last round, each fix
// on its own and the work not in it yet; a file as a one-column diff with its threads at
// their lines. Where this viewer writes (the socket, or --review), it replies, resolves,
// reopens, comments on picked lines or the whole review, and approves or asks for changes;
// every write carries the page's version, so a page that changed meanwhile is read again.

import { useMemo, useState, type ReactNode } from 'react';
import { useMutation, useQueryClient } from '@tanstack/react-query';
import { ArrowLeft, Check, CornerDownRight, RotateCcw } from 'lucide-react';
import { ApiError, keys, postJson, useInfo, usePage, useReview, useReviewFile, type ChangedFile, type Review, type Sides, type Thread } from './api';
import { atText, CommentOn, DiffView, usePick } from './diff';
import { hunks, whole } from './linediff';
import { Empty, Failed, Field, FileStatus, Head, PathText, Row, Section, Segmented, Skeleton, States, WriteError } from './parts';
import { Link, navigate } from './router';
import { Shell } from './Shell';
import { Chip, Html, PageLink } from './ui';
import { plural, reviewOf, reviewTitle, short } from './words';

const q = encodeURIComponent;

/** A write to the review with its version; a page changed meanwhile is read again and the
 * write is refused, never lost silently. */
function useWrite(id: string, onDone?: () => void) {
  const qc = useQueryClient();
  const m = useMutation({
    mutationFn: async ({ action, body }: { action: string; body: Record<string, unknown> }) => {
      const r = qc.getQueryData<Review>(keys.review(id));
      return postJson<Review>(`/api/reviews/${q(id)}/${action}`, { version: r?.version, ...body });
    },
    onSuccess: async (r) => {
      // one asked for before the write would put the review back as it was
      await qc.cancelQueries({ queryKey: keys.review(id), exact: true });
      qc.setQueryData(keys.review(id), r);
      onDone?.();
    },
    onError: () => void qc.invalidateQueries({ queryKey: keys.review(id) }),
  });
  const changed = m.error instanceof ApiError && m.error.status === 409;
  return { ...m, error: changed ? 'The review changed while you wrote; it has been read again. Send it again.' : m.error };
}

/** A box that writes to the review: a reply, a comment on the whole of it, what has to change. */
function Writer({ id, action, body = {}, label, placeholder, button, cancel, onDone }: { id: string; action: string; body?: Record<string, unknown>; label: string; placeholder: string; button: string; cancel?: () => void; onDone?: () => void }) {
  const [text, setText] = useState('');
  const w = useWrite(id, () => {
    setText('');
    onDone?.();
  });
  const send = () => text.trim() && !w.isPending && w.mutate({ action, body: { ...body, text } });
  return (
    <div className="stack">
      <Field label={label} rows={2} placeholder={`${placeholder} (⌘ or Ctrl with Enter sends)`} value={text} onChange={setText} send={send} autoFocus={!!cancel} />
      <div className="line end">
        <WriteError error={w.error} />
        {cancel && <button type="button" className="btn" onClick={cancel}>Cancel</button>}
        <button type="button" className="btn primary" disabled={!text.trim() || w.isPending} onClick={send}>{button}</button>
      </div>
    </div>
  );
}

function ThreadCard({ r, t, canWrite, onOpen }: { r: Review; t: Thread; canWrite: boolean; onOpen?: () => void }) {
  const [replying, setReplying] = useState(false);
  const w = useWrite(r.id);
  const human = !r.author.startsWith('agent:');
  const act = (action: string, label: string, icon: ReactNode) => (
    <button type="button" className="btn small" disabled={w.isPending} aria-label={`${label} T${t.n}`} onClick={() => w.mutate({ action, body: { thread: `T${t.n}` } })}>
      {icon} {label}
    </button>
  );
  return (
    <div className="card pad stack thread" data-state={t.state}>
      <div className="line">
        <b className="mono">T{t.n}</b>
        <Chip is={t.state} />
        {t.anchor.path ? (
          <button type="button" className="linkish mono" onClick={onOpen} disabled={!onOpen}>{t.anchor.raw}</button>
        ) : (
          <span className="aside">on the whole review</span>
        )}
      </div>
      {t.quote.length > 0 && <pre className="quote">{t.quote.join('\n')}</pre>}
      {t.replies.map((rep, i) => (
        <div key={i}>
          <div className="line">
            <b>{rep.author}</b>
            {rep.action && <Chip is={rep.action}>{rep.action}{rep.commit ? ` in ${short(rep.commit)}` : ''}</Chip>}
            <span className="aside">{rep.when}</span>
          </div>
          {rep.text && <div className="said">{rep.text}</div>}
        </div>
      ))}
      {canWrite && !replying && (
        <div className="line">
          <button type="button" className="btn small" onClick={() => setReplying(true)} aria-label={`Reply to T${t.n}`}><CornerDownRight size={13} /> Reply</button>
          {human && t.state !== 'resolved' && act('resolve', 'Resolve', <Check size={13} />)}
          {(t.state === 'resolved' || t.state === 'addressed') && act('reopen', 'Reopen', <RotateCcw size={13} />)}
          <WriteError error={w.error} />
        </div>
      )}
      {canWrite && replying && <Writer id={r.id} action="reply" body={{ thread: `T${t.n}` }} label={`Your reply to T${t.n}`} placeholder="Your reply" button="Reply" onDone={() => setReplying(false)} cancel={() => setReplying(false)} />}
    </div>
  );
}

const Threads = ({ of, card }: { of: Thread[]; card: (t: Thread) => ReactNode }) => <div className="stack wide">{of.map(card)}</div>;

/** The page's *Summary*, as the server renders it. */
function useSummary(id: string): string | null {
  const { data } = usePage(id);
  return useMemo(() => {
    const h = data?.html;
    if (!h) return null;
    const start = h.search(/<h2[^>]*>Summary<\/h2>/);
    const end = h.search(/<h2[^>]*>Threads<\/h2>/);
    return start >= 0 ? h.slice(h.indexOf('</h2>', start) + 5, end > start ? end : undefined) : null;
  }, [data?.html]);
}

export function ReviewView({ id, search }: { id: string; search: URLSearchParams }) {
  const { data, error, refetch } = useReview(id);
  const r = data?.id === id ? data : undefined;
  return (
    <Shell title={r ? reviewTitle(r) : id} wide={search.has('file')}>
      <States of={r} error={error} retry={refetch} skeleton={<Skeleton of="page" />} missing={id}>
        {(r) => <ReviewBody r={r} search={search} />}
      </States>
    </Shell>
  );
}

type Tab = 'overview' | 'threads' | 'files';

function ReviewBody({ r, search }: { r: Review; search: URLSearchParams }) {
  const { data: info } = useInfo();
  const summary = useSummary(r.id);
  const canWrite = !!info?.review;
  const human = !r.author.startsWith('agent:');
  const tab = (search.get('tab') ?? 'overview') as Tab;
  const file = search.get('file');
  const get = (k: string) => search.get(k) ?? undefined;
  const shown: Sides | null = file ? { path: file, old: get('old'), work: get('work') === '1', from: get('from'), to: get('to') } : null;
  const go = (p: Record<string, string | undefined>) => {
    const s = new URLSearchParams(Object.entries(p).filter((e): e is [string, string] => !!e[1]));
    navigate(`reviews/${q(r.id)}${s.size ? `?${s}` : ''}`);
  };
  const openFile = (s: Sides) => go({ tab: 'files', file: s.path, old: s.old, work: s.work ? '1' : undefined, from: s.from, to: s.to });
  const open = r.threads.filter((t) => t.state === 'open' || t.state === 'addressed');
  // a thread opens at the commit it is on: the working tree, a fix read on its own, or the head
  const threadOpen = (t: Thread) => {
    const { path, commit } = t.anchor;
    if (!path) return undefined;
    if (commit === 'work') return () => openFile({ path, work: true });
    const fix = commit && !r.head.startsWith(commit) ? r.fixes.find((f) => f.sha.startsWith(commit)) : undefined;
    return () => openFile(fix ? { path, from: fix.parent, to: fix.sha } : { path });
  };
  const card = (t: Thread) => <ThreadCard key={t.n} r={r} t={t} canWrite={canWrite} onOpen={threadOpen(t)} />;
  const settled = (t: Thread) => Number(t.state === 'resolved');
  return (
    <>
      <Head title={reviewTitle(r)} crumbs={<><Link to="reviews">Reviews</Link> <span>/</span> <span className="id">{r.id}</span></>}>
        <Chip is={r.status} dot />
        <span className="chip wraps">{reviewOf(r)}</span>
        <span className="aside mono">{short(r.base)}..{short(r.head)}</span>
        {r.about.map((a) => <PageLink key={a} id={a} className="chip" />)}
      </Head>
      <Segmented<Tab>
        label="Show"
        options={[
          { value: 'overview', label: 'Overview' },
          { value: 'threads', label: 'Threads', extra: open.length > 0 && <span className="n">{open.length}</span> },
          { value: 'files', label: 'Files', extra: <span className="n">{r.files.length + r.unreviewed.length}</span> },
        ]}
        value={tab}
        onChange={(t) => go({ tab: t === 'overview' ? undefined : t })}
      />
      {shown ? (
        <ReviewFile r={r} shown={shown} canWrite={canWrite} back={() => go({ tab: 'files' })} />
      ) : tab === 'files' ? (
        <FileLists r={r} openFile={openFile} />
      ) : tab === 'threads' ? (
        r.threads.length ? <Threads of={[...r.threads].sort((a, b) => settled(a) - settled(b) || a.n - b.n)} card={card} /> : <Empty>No threads yet. Pick a line of a file, under Files, to start one.</Empty>
      ) : (
        <>
          {r.problems.length > 0 && <div className="error"><ul>{r.problems.map((p, i) => <li key={i}>{p}</li>)}</ul></div>}
          <div className="card pad">
            {summary?.trim() ? <Html html={summary} /> : r.summary.trim() ? <div className="prose said">{r.summary}</div> : <span className="muted">No overview yet: its author has not said what it is.</span>}
          </div>
          {canWrite && human && (r.status === 'open' || r.status === 'changes_requested') && <Verdict r={r} />}
          <Section title="Threads" n={`${open.length} open of ${r.threads.length}`} />
          {open.length ? <Threads of={open} card={card} /> : <Empty>No open threads.</Empty>}
          {canWrite && (
            <div className="card pad">
              <Writer id={r.id} action="comment" label="A comment on the whole review" placeholder="A comment on the whole review" button="Comment" />
            </div>
          )}
        </>
      )}
    </>
  );
}

function Verdict({ r }: { r: Review }) {
  const w = useWrite(r.id);
  const [asking, setAsking] = useState(false);
  return (
    <div className="card pad stack">
      <div className="line">
        <b className="grow">Your verdict</b>
        <button type="button" className="btn" onClick={() => setAsking(!asking)} aria-expanded={asking}>Request changes</button>
        <button type="button" className="btn primary" disabled={w.isPending} onClick={() => w.mutate({ action: 'approve', body: {} })}>
          <Check size={14} /> Approve
        </button>
      </div>
      <WriteError error={w.error} />
      {asking && <Writer id={r.id} action="request-changes" label="What has to change" placeholder="What has to change first" button="Request changes" onDone={() => setAsking(false)} />}
    </div>
  );
}

function FileLists({ r, openFile }: { r: Review; openFile: (s: Sides) => void }) {
  const threads = (path: string, sha: string) => r.threads.filter((t) => t.anchor.path === path && !!t.anchor.commit && sha.startsWith(t.anchor.commit) && t.state !== 'resolved').length;
  const list = (title: string, about: string, files: ChangedFile[], sides: (f: ChangedFile) => Sides, sha: string) =>
    files.length > 0 && (
      <div key={title}>
        <Section title={title} n={files.length} about={about} />
        <div className="card">
          {files.map((f) => {
            const n = threads(f.path, f.to ?? sha);
            return (
              <Row key={`${f.path}${f.to ?? ''}`} onClick={() => openFile(sides(f))}>
                <FileStatus s={f.status} />
                <span className="grow">
                  <PathText path={f.path} />
                  {f.old && <span className="t2">from {f.old}</span>}
                  {f.commit && <span className="t2">at {f.commit.short} {f.commit.subject}</span>}
                </span>
                {n > 0 && <span className="chips"><Chip is="open">{plural(n, 'thread')}</Chip></span>}
              </Row>
            );
          })}
        </div>
      </div>
    );
  const since = r.since;
  return (
    <>
      {!!r.commits?.length && (
        <>
          <Section title="Commits of the phase" n={r.commits.length} about="Those that changed its page and those it claims; other work in between is left out." />
          <div className="card">
            {r.commits.map((c) => (
              <Row key={c.sha}>
                <span className="id">{c.short}</span>
                <span className="grow">{c.subject}</span>
              </Row>
            ))}
          </div>
        </>
      )}
      {list('Changes', r.commits ? 'Each file between its first and last commit of the phase, or at each commit when other work changed it in between.' : `${short(r.base)}..${short(r.head)}`, r.files, (f) => ({ path: f.path, old: f.old, from: f.from, to: f.to }), r.head)}
      {since && list(`Since round ${r.rounds.length}`, `What changed since the review was last brought up to date, ${short(since.from)}..${short(r.head)}.`, since.files, (f) => ({ path: f.path, old: f.old, from: f.from ?? since.from, to: f.to ?? r.head }), r.head)}
      {r.fixes.map((fx) => list(`Fix ${fx.short}`, `${fx.subject}${fx.threads.length ? `; addresses ${fx.threads.map((n) => `T${n}`).join(', ')}` : ''}`, fx.files, (f) => ({ path: f.path, old: f.old, from: fx.parent, to: fx.sha }), fx.sha))}
      {list('Not in the review yet', 'Committed after its head, or not committed; a comment on what is not committed says so (@ work).', r.unreviewed, (f) => ({ path: f.path, work: true }), 'work')}
      {!r.files.length && !r.unreviewed.length && <Empty>No changed files.</Empty>}
    </>
  );
}

function ReviewFile({ r, shown, canWrite, back }: { r: Review; shown: Sides; canWrite: boolean; back: () => void }) {
  const sha = shown.work ? 'work' : shown.to ?? r.head;
  const sides = useReviewFile(r.id, shown);
  const here = r.threads.filter((t) => t.anchor.path === shown.path && t.anchor.to && t.state !== 'outdated' && (sha === 'work' ? t.anchor.commit === 'work' : !!t.anchor.commit && sha.startsWith(t.anchor.commit)));
  const [full, setFull] = useState(false);
  const hs = useMemo(() => {
    if (!sides.data) return [];
    const h = hunks(sides.data.base, sides.data.head, full ? 1e9 : undefined);
    return h.length ? h : here.length ? whole(sides.data.head) : [];
  }, [sides.data, full, here.length]);
  const { sel, pick, clear } = usePick();
  const w = useWrite(r.id, clear);
  const commit = shown.work ? 'work' : shown.to && !r.head.startsWith(shown.to) ? shown.to : undefined;
  const between = shown.work ? 'not in the review yet' : shown.from ? `${short(shown.from)}..${short(shown.to!)}` : `${short(r.base)}..${short(r.head)}`;
  return (
    <>
      <div className="line">
        <button type="button" className="btn small" onClick={back}><ArrowLeft size={13} /> Files</button>
        <PathText path={shown.path} />
        <span className="aside grow">{between}</span>
        <button type="button" className="btn small" aria-pressed={full} onClick={() => setFull(!full)}>Whole file</button>
      </div>
      {sides.error && !sides.data ? <Failed error={sides.error} retry={sides.refetch} />
        : !sides.data ? <div className="card pad"><Skeleton of="text" /></div>
        : !hs.length ? <Empty>No differences.</Empty>
        : <DiffView hunks={hs} sel={sel} pick={canWrite ? pick : undefined} after={(l) => l.op !== '-' && here.filter((t) => t.anchor.to === l.b).map((t) => <div key={t.n} className="inline-thread"><ThreadCard r={r} t={t} canWrite={canWrite} /></div>)} />}
      {canWrite && sel && (
        <CommentOn sel={sel} at={shown.work ? 'not committed yet' : `at ${short(commit ?? r.head)}`} busy={w.isPending} error={w.error} cancel={clear} send={(text) => w.mutate({ action: 'comment', body: { at: atText(shown.path, sel), commit, text } })} />
      )}
    </>
  );
}
