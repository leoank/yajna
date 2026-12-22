// The changes view (ADR-0038) and its actions (ADR-0040): a worktree's conflicted, staged, changed and
// untracked files and its commits, a file's diff in one column, and, where the server lets this viewer
// write, staging and unstaging a file or a hunk and committing. Every write names what was shown (a
// hunk's ID, the staged tree), so nothing unseen is staged or committed; a refusal says so and the
// view reads again.

import { useMemo, useState } from 'react';
import { useMutation, useQueryClient } from '@tanstack/react-query';
import { ArrowLeft, Check, ChevronRight, FileText, GitCommitHorizontal, Minus, Plus } from 'lucide-react';
import { keys, postJson, readReview, useCommits, useDiff, useGitStatus, useInfo, useReviewsIn, useWorktrees, type Change, type LoggedCommit, type Worktree } from './api';
import { base, notebookBase, scope, shownWorktree } from './base';
import { atText, CommentOn, DiffView, parseUnified, usePick, type Lines } from './diff';
import { Empty, Failed, Field, FileStatus, Head, More, PathText, Row, Section, Sk, Skeleton, WriteError } from './parts';
import { fileTo, Link, navigate } from './router';
import { dirty, Shell } from './Shell';
import { Chip } from './ui';
import { fullTime, plural, reviewTitle, short, when } from './words';

/** Where the worktree a changes view looks at is served. */
function rootOf(w: Worktree | undefined): string {
  if (!w) return base;
  return w.current ? notebookBase : `${notebookBase}/${w.url.replace(/\/$/, '')}`;
}

type Go = (p: Record<string, string | undefined>) => void;
/** The path a renamed file had, as the files view names it. */
const oldPath = (c: Change) => (c.old && c.path?.endsWith(c.rel) ? c.path.slice(0, c.path.length - c.rel.length) + c.old : undefined);

export function Changes({ search }: { search: URLSearchParams }) {
  const { data: all, isLoading } = useWorktrees();
  // in a project's scope, the project's worktrees, or the served checkout when it has none (ADR-0043)
  const mine = scope ? all?.filter((w) => w.branch?.startsWith(`${scope!.slug}/`)) : all;
  const wts = scope && all && !mine?.length ? all.filter((w) => w.current) : mine;
  const get = (k: string) => search.get(k) ?? undefined;
  const many = (wts?.length ?? 0) > 1;
  // one worktree, or a server of one checkout: straight to it
  const chosen = get('wt') ?? (wts && !many ? wts[0]?.name ?? '' : scope ? null : shownWorktree);
  const w = wts?.find((x) => x.name === chosen);
  const go: Go = (params) => {
    const s = new URLSearchParams(Object.entries(params).filter((e): e is [string, string] => e[1] !== undefined));
    navigate(`changes${s.size ? `?${s}` : ''}`);
  };
  if (isLoading && !wts) return <Shell title="Changes"><Skeleton of="rows" /></Shell>;
  if (chosen === null) return <WorktreeList list={wts ?? []} />;
  const path = get('file');
  if (path) return <FileDiff wt={w} wtName={chosen} path={path} rel={get('rel')} old={get('old')} from={get('from') ?? 'HEAD'} to={get('to') ?? 'WORK'} what={get('what') ?? ''} back={() => go({ wt: chosen || undefined })} />;
  return <WorktreeChanges w={w} name={chosen} many={many} go={go} />;
}

function WorktreeList({ list }: { list: Worktree[] }) {
  const counts = (w: Worktree) =>
    [w.conflicted && `${w.conflicted} conflicted`, w.staged && `${w.staged} staged`, w.changed && `${w.changed} changed`, w.untracked && `${w.untracked} untracked`].filter(Boolean).join(' · ') || 'Nothing uncommitted';
  return (
    <Shell title="Changes">
      <Head title="Changes">
        <span className="aside">{scope ? `What is not committed in each of ${scope.slug}’s worktrees.` : 'What is not committed in each worktree of the notebook.'}</span>
      </Head>
      <div className="card">
        {list.map((w) => (
          <Row key={w.name} to={`changes?wt=${encodeURIComponent(w.name)}`}>
            <span className="grow">
              <span className="t">{w.name}</span>
              <span className="t2">{counts(w)}</span>
            </span>
            <span className="chips">
              {w.current && <span className="chip">served here</span>}
              {dirty(w) > 0 && <Chip is="pending">{plural(dirty(w), 'file')}</Chip>}
            </span>
          </Row>
        ))}
      </div>
    </Shell>
  );
}

function WorktreeChanges({ w, name, many, go }: { w?: Worktree; name: string; many: boolean; go: Go }) {
  const api = rootOf(w);
  const qc = useQueryClient();
  const { data: info } = useInfo();
  const canWrite = !!info?.review;
  const status = useGitStatus(api);
  const s = status.data;
  const log = useCommits(api, status.root, s?.head);
  const [message, setMessage] = useState('');
  const write = useMutation({
    mutationFn: async (what: { action: 'stage' | 'unstage'; files: Change[] } | { action: 'commit' }) => {
      if (what.action === 'commit') return void (await postJson('/api/git/commit', { path: status.root, message, tree: s?.tree }, api));
      for (const f of what.files) if (f.path) await postJson(`/api/git/${what.action}`, { path: f.path, old: oldPath(f) }, api);
    },
    onSuccess: (_, what) => what.action === 'commit' && setMessage(''),
    onSettled: () => {
      void qc.invalidateQueries({ queryKey: keys.status(api) });
      void qc.invalidateQueries({ queryKey: keys.worktrees });
    },
  });
  const open = (c: Change, from: string, to: string, what: string) => c.path && go({ wt: name || undefined, file: c.path, rel: c.rel, old: oldPath(c), from, to, what });
  const section = (title: string, files: Change[], from: string, to: string, act?: 'stage' | 'unstage') => {
    if (!files.length) return null;
    const word = act === 'stage' ? 'Stage' : 'Unstage';
    const icon = act === 'stage' ? <Plus size={13} /> : <Minus size={13} />;
    const some = canWrite && act && files.some((f) => f.path);
    return (
      <>
        <Section title={title} n={files.length}>
          {some && <button type="button" className="btn small" disabled={write.isPending} onClick={() => write.mutate({ action: act, files })}>{word} all</button>}
        </Section>
        <div className="card">
          {files.map((c) => (
            <Row
              key={c.rel}
              onClick={c.path ? () => open(c, from, to, title.toLowerCase()) : undefined}
              side={canWrite && act && c.path && (
                <button type="button" className="btn small" title={`${word} this file`} aria-label={`${word} ${c.rel}`} disabled={write.isPending} onClick={() => write.mutate({ action: act, files: [c] })}>{icon}</button>
              )}
            >
              <FileStatus s={c.status} />
              <span className="grow">
                <PathText path={c.rel} />
                {c.old && <span className="t2">from {c.old}</span>}
                {!c.path && <span className="t2">outside the folders shown under Files</span>}
              </span>
            </Row>
          ))}
        </div>
      </>
    );
  };
  const sync = s && [s.ahead && `${s.ahead} ahead`, s.behind && `${s.behind} behind`].filter(Boolean).join(', ');
  const nothing = s && !s.conflicted.length && !s.staged.length && !s.unstaged.length && !s.untracked.length;
  return (
    <Shell title={name ? `Changes in ${name}` : 'Changes'}>
      <Head title={name || s?.branch || 'This checkout'} crumbs={<>{many && <><Link to="changes">Changes</Link> <span>/</span></>} <span className="type">worktree</span></>}>
        <span className="aside">{s ? [s.upstream && `${s.upstream}${sync ? `: ${sync}` : ''}`, s.head && short(s.head)].filter(Boolean).join(' · ') : <Sk px={160} />}</span>
      </Head>
      <WriteError error={write.error} />
      {status.error && !s && <Failed error={status.error} retry={status.refetch} />}
      {!s && !status.error && <Skeleton of="rows" n={4} />}
      {s && (
        <>
          {section('Conflicted', s.conflicted, 'HEAD', 'WORK')}
          {section('Staged', s.staged, 'HEAD', 'INDEX', 'unstage')}
          {canWrite && s.staged.length > 0 && (
            <div className="card pad stack">
              <Field label="The commit's message" rows={3} placeholder="What these changes do, and why" value={message} onChange={setMessage} />
              <div className="line">
                <span className="aside grow">Commits the {plural(s.staged.length, 'staged file')} as git is set up on that machine.</span>
                <button type="button" className="btn primary" disabled={!message.trim() || write.isPending || !s.tree} onClick={() => write.mutate({ action: 'commit' })}>
                  <GitCommitHorizontal size={15} /> Commit
                </button>
              </div>
            </div>
          )}
          {section('Changed', s.unstaged, 'INDEX', 'WORK', 'stage')}
          {section('Untracked', s.untracked, 'HEAD', 'WORK', 'stage')}
          {nothing && <Empty><Check size={16} /> Nothing uncommitted.</Empty>}
        </>
      )}
      <Section title="Commits" />
      {log.error && !log.items ? <Failed error={log.error} retry={log.refetch} />
        : !log.items ? <Skeleton of="rows" n={5} />
        : !log.items.length ? <Empty>No commits yet.</Empty>
        : <div className="card">{log.items.map((c) => <CommitRow key={c.sha} c={c} open={open} />)}</div>}
      <More list={log} label="Older" />
    </Shell>
  );
}

/** A commit, and under it its files once it is opened. */
function CommitRow({ c, open }: { c: LoggedCommit; open: (c: Change, from: string, to: string, what: string) => void }) {
  return (
    <details className="commit">
      <summary className="row">
        <ChevronRight size={15} className="twist" />
        <span className="grow">
          <span className="t">{c.subject}</span>
          <span className="t2">
            <span className="mono">{c.short}</span> · {c.author} · <time title={fullTime(c.time)}>{when(c.time)}</time> · {plural(c.files.length, 'file')}
          </span>
        </span>
      </summary>
      {c.files.map((f) => (
        <Row key={f.rel} className="nested" onClick={f.path && c.parents.length ? () => open(f, `${c.sha}^`, c.sha, `${c.short} ${c.subject}`) : undefined}>
          <FileStatus s={f.status} />
          <span className="grow"><PathText path={f.rel} /></span>
        </Row>
      ))}
    </details>
  );
}

/** Where a comment goes (ADR-0040): the worktree's open review, opened for its branch when there is
 * none; on `main`, an open review of this checkout, else a word to open one. */
function Comment({ api, wt, rel, sel, commit, done }: { api: string; wt?: Worktree; rel: string; sel: Lines; commit: string; done: (said: string | null) => void }) {
  const qc = useQueryClient();
  const status = useGitStatus(api);
  const branch = wt?.branch ?? status.data?.branch ?? null;
  const own = (useReviewsIn(api).items ?? []).filter((r) => ['open', 'changes_requested'].includes(r.status) && !r.elsewhere);
  const ofBranch = own.find((r) => r.kind === 'branch' && r.ref === branch);
  const choices = ofBranch ? [ofBranch] : [...own].sort((a, b) => b.id.localeCompare(a.id));
  const [chosen, setChosen] = useState('');
  const target = choices.find((r) => r.id === chosen) ?? choices[0];
  const onMain = !branch || branch === 'main' || branch === 'master';
  const send = useMutation({
    mutationFn: async (text: string) => {
      const id = target?.id ?? (await postJson<{ id: string }>('/api/reviews', { branch }, api)).id;
      const { version } = await readReview(id, api);
      await postJson(`/api/reviews/${encodeURIComponent(id)}/comment`, { version, at: atText(rel, sel), commit, text }, api);
      return id;
    },
    onSuccess: (id) => {
      void qc.invalidateQueries({ queryKey: keys.reviews });
      done(`Added to ${id}.`);
    },
  });
  const where =
    choices.length > 1 ? (
      <select className="input" aria-label="The review it goes to" value={target?.id} onChange={(e) => setChosen(e.target.value)}>
        {choices.map((r) => <option key={r.id} value={r.id}>{reviewTitle(r)}</option>)}
      </select>
    ) : (
      <span className="aside">{target ? `goes to ${target.id}` : onMain ? 'No review is open here: open one first, under Reviews.' : `opens a review of ${branch}`}</span>
    );
  return <CommentOn sel={sel} at={commit === 'work' ? 'not committed yet' : `at ${short(commit)}`} where={where} busy={send.isPending} error={send.error} off={!target && onMain} send={(t) => send.mutate(t)} cancel={() => done(null)} />;
}

function FileDiff({ wt, wtName, path, rel, old, from, to, what, back }: { wt?: Worktree; wtName: string; path: string; rel?: string; old?: string; from: string; to: string; what: string; back: () => void }) {
  const api = rootOf(wt);
  const qc = useQueryClient();
  const { data: info } = useInfo();
  const live = to === 'WORK' || to === 'INDEX';
  const act = !info?.review ? undefined : from === 'INDEX' && to === 'WORK' ? 'stage' : from === 'HEAD' && to === 'INDEX' ? 'unstage' : undefined;
  const of = { path, old, from, to };
  const { data: d, error, refetch } = useDiff(api, of);
  const write = useMutation({
    mutationFn: (hunk?: string) => postJson<unknown>(`/api/git/${act}`, { path, old, hunk }, api),
    onSettled: () => {
      void qc.invalidateQueries({ queryKey: keys.diff(api, of) });
      void qc.invalidateQueries({ queryKey: keys.status(api) });
    },
  });
  const shown = useMemo(() => d && parseUnified(d), [d]);
  // comments: on lines of the working tree (`@ work`) or of a commit, where this viewer writes
  const commit = to === 'WORK' ? 'work' : /^[0-9a-f]{7,40}$/.test(to) ? to : null;
  const { sel, pick, clear } = usePick();
  const [said, setSaid] = useState('');
  const icon = act === 'stage' ? <Plus size={13} /> : <Minus size={13} />;
  const word = act === 'stage' ? 'Stage' : 'Unstage';
  return (
    <Shell title={path.slice(path.lastIndexOf('/') + 1)} wide>
      <Head title={<PathText path={path} />} crumbs={<><button type="button" className="btn small" onClick={back}><ArrowLeft size={13} /> {wtName || 'Changes'}</button> <span>{what}</span></>}>
        {live && <Link to={fileTo(path)} className="btn small"><FileText size={13} /> Open the file</Link>}
        {act && <button type="button" className="btn small" disabled={write.isPending} onClick={() => write.mutate(undefined)}>{icon} {word} the file</button>}
        <WriteError error={write.error} />
      </Head>
      {error && !d ? <Failed error={error} retry={refetch} />
        : !d || !shown ? <div className="card pad"><Skeleton of="text" /></div>
        : d.binary ? <Empty>A binary file: no lines to show.</Empty>
        : !d.diff.trim() ? <Empty>No differences.</Empty>
        : (
          <DiffView
            {...shown}
            sel={sel}
            pick={info?.review && rel && commit ? pick : undefined}
            action={act && ((h) => h.id && <button type="button" className="btn small" disabled={write.isPending} onClick={() => write.mutate(h.id)}>{icon} {word} hunk</button>)}
          />
        )}
      {sel && rel && commit && <Comment api={api} wt={wt} rel={rel} sel={sel} commit={commit} done={(s) => { clear(); setSaid(s ?? ''); }} />}
      <p className="hint" role="status">{said}</p>
      {d?.truncated && <p className="hint">The diff is cut off: it is over 4 MB.</p>}
    </Shell>
  );
}
