// The Reviews screen: what waits for you (ADR-0046), in the order it unblocks work, approved from here
// where this viewer writes; opening a review; and every review, unfinished first.

import { useState, type ReactNode } from 'react';
import { useMutation, useQueryClient } from '@tanstack/react-query';
import { Check, X } from 'lucide-react';
import { ApiError, keys, postJson, useInbox, useInfo, useList, useProjects, useReviews, type Inbox, type InboxReview } from './api';
import { scope } from './base';
import { Command, Empty, Field, Head, More, Row, Section, States, WriteError } from './parts';
import { fileTo, navigate } from './router';
import { Shell } from './Shell';
import { Chip } from './ui';
import { plural, reviewOf, reviewTitle } from './words';

const q = encodeURIComponent;

export function Reviews() {
  const [everyone, setEveryone] = useState(false);
  const { data: projects } = useProjects();
  // in a project's scope, the reviews of its work (ADR-0043), asked of the server
  const mine = scope && !everyone ? projects?.projects.find((p) => p.slug === scope!.slug)?.id : undefined;
  const list = useReviews(mine, !scope || everyone || !!mine);
  return (
    <Shell title="Reviews">
      <Head title="Reviews">
        <span className="aside">{mine ? `Those of ${scope!.slug}, unfinished first.` : 'Those of every worktree, unfinished first.'}</span>
        {scope && (
          <button type="button" className="linkish" onClick={() => setEveryone(!everyone)}>
            {everyone ? `Only ${scope.slug}’s` : 'Show all'}
          </button>
        )}
      </Head>
      <NewReview />
      <Waiting project={mine} />
      <Section title="All reviews" n={list.items && list.total} />
      <States of={list.items} error={list.error} retry={list.refetch}>
        {(all) =>
          all.length ? (
            <div className="card">
              {all.map((r) => (
                <Row key={r.id} to={`reviews/${q(r.id)}`} className="page-row">
                  <span className="id">{r.id}</span>
                  <span className="grow">
                    <span className="t">{reviewTitle(r)}</span>
                    <span className="t2">{[reviewOf(r), r.elsewhere && `in ${r.elsewhere}`].filter(Boolean).join(' · ')}</span>
                  </span>
                  <span className="chips">
                    {r.open > 0 && <Chip is="open">{plural(r.open, 'thread')} open</Chip>}
                    <Chip is={r.status} dot />
                  </span>
                </Row>
              ))}
            </div>
          ) : (
            <Empty>No reviews yet. <code>yajna review open</code> opens one, of a branch, a phase, a page or a range.</Empty>
          )
        }
      </States>
      <More list={list} />
    </Shell>
  );
}

/** Open a review from here: of an active phase (picked), or of any page, range or branch `yajna
 * review open` takes. */
function NewReview() {
  const qc = useQueryClient();
  const { data: info } = useInfo();
  const { items: phases } = useList('phase', !!info?.review);
  const [shown, setShown] = useState(false);
  const [target, setTarget] = useState('');
  const [title, setTitle] = useState('');
  const open = useMutation({
    mutationFn: () => postJson<{ id: string }>('/api/reviews', { target, title }),
    onSuccess: (r) => {
      void qc.invalidateQueries({ queryKey: keys.reviews });
      void qc.invalidateQueries({ queryKey: keys.inbox });
      navigate(`reviews/${q(r.id)}`);
    },
  });
  if (!info?.review) return null;
  if (!shown) return <button type="button" className="btn" onClick={() => setShown(true)}>New review</button>;
  // in a project's scope the server lists only its pages (ADR-0043)
  const active = (phases ?? []).filter((p) => p.status === 'active');
  const go = () => target.trim() && !open.isPending && open.mutate();
  return (
    <div className="card pad stack">
      <b>New review</b>
      {active.length > 0 && (
        <div className="line">
          {active.map((p) => (
            <button key={p.id} type="button" className="chip" aria-pressed={target === p.id} onClick={() => setTarget(p.id)} title={p.id}>
              {p.title}
            </button>
          ))}
        </div>
      )}
      <Field label="Of" showLabel placeholder="PHS-…, a page's ID, A..B or a branch" value={target} onChange={setTarget} autoFocus />
      <Field label="Title, if its own will not do" showLabel value={title} onChange={setTitle} />
      <div className="line end">
        <WriteError error={open.error} />
        <button type="button" className="btn" onClick={() => setShown(false)}>Cancel</button>
        <button type="button" className="btn primary" disabled={!target.trim() || open.isPending} onClick={go}>Open</button>
      </div>
    </div>
  );
}

const GROUPS: { key: InboxReview['group']; title: string; about: string }[] = [
  { key: 'merge', title: 'To merge', about: 'Branches waiting for your approval.' },
  { key: 'sign', title: 'To approve', about: 'A yes approves the pages listed too.' },
  { key: 'read', title: 'To read when you like', about: 'Nothing waits on these.' },
];

/** A proposed decision answered: accepted with a click, rejected with the reason, which the record keeps. */
function Answer({ d, busy, accept }: { d: NonNullable<Inbox['decisions']>[number]; busy: boolean; accept: () => void }) {
  const qc = useQueryClient();
  const [why, setWhy] = useState<string | null>(null);
  const reject = useMutation({
    mutationFn: () => postJson('/api/decisions/reject', { path: d.path, why }),
    onSuccess: () => void qc.invalidateQueries({ queryKey: keys.inbox }),
  });
  const go = () => !!why?.trim() && !reject.isPending && reject.mutate();
  if (why === null)
    return (
      <span className="line">
        <button type="button" className="btn" disabled={busy} onClick={() => setWhy('')} aria-label={`Reject ${d.number}`}><X size={14} /> Reject</button>
        <Act label="Accept" text={`Accept ${d.number}`} busy={busy} go={accept} command="" />
      </span>
    );
  return (
    <div className="stack reject">
      <Field label={`Why ${d.number} is rejected`} placeholder="Why not? The record keeps it, so it is not proposed again" rows={2} autoFocus value={why} onChange={setWhy} send={go} />
      <div className="line end">
        <WriteError error={reject.error} />
        <button type="button" className="btn" onClick={() => setWhy(null)}>Keep it</button>
        <button type="button" className="btn primary" disabled={!why.trim() || reject.isPending} onClick={go}>Reject</button>
      </div>
    </div>
  );
}

/** One thing to approve or accept: the button where this viewer writes, else the command. */
function Act({ label, busy, go, command, text }: { label: string; busy: boolean; go?: () => void; command: string; text?: string }) {
  if (!go) return <Command>{command}</Command>;
  return (
    <button type="button" className="btn" disabled={busy} onClick={go} aria-label={text}>
      <Check size={14} /> {label}
    </button>
  );
}

function Waiting({ project }: { project?: string }) {
  const qc = useQueryClient();
  const { data } = useInbox();
  const { data: info } = useInfo();
  const write = useMutation({
    mutationFn: async (what: { reviews?: InboxReview[]; pages?: string[]; decisions?: string[] }) => {
      // one after another; each is checked by the server as `yajna review approve` checks it
      for (const r of what.reviews ?? []) await postJson(`/api/reviews/${q(r.id)}/approve`, { version: r.version });
      if (what.pages) await postJson('/api/approve', { ids: what.pages });
      if (what.decisions) await postJson('/api/decisions/accept', { paths: what.decisions });
    },
    onSettled: () => {
      void qc.invalidateQueries({ queryKey: keys.inbox });
      void qc.invalidateQueries({ queryKey: keys.reviews });
    },
  });
  if (!data) return null;
  // in a project's scope, its own (ADR-0043)
  const mine = <T extends { project: string | null; ref?: string }>(all: T[]) => (project ? all.filter((x) => x.project === project || x.ref?.startsWith(`${scope!.slug}/`)) : all);
  const reviews = mine(data.reviews);
  const pages = data.pages.filter((p) => p.needed);
  const decisions = mine<NonNullable<Inbox['decisions']>[number]>(data.decisions ?? []);
  if (!reviews.length && !pages.length && !decisions.length) return null;
  const ready = reviews.filter((r) => r.approvable && r.group !== 'read');
  const can = info?.review;
  const all = (label: string, what: Parameters<typeof write.mutate>[0]): ReactNode =>
    can && (
      <button type="button" className="btn small" disabled={write.isPending} onClick={() => write.mutate(what)}>
        <Check size={14} /> {label}
      </button>
    );
  const changed = write.error instanceof ApiError && write.error.status === 409;
  return (
    <>
      <Section title="Waiting for you">{ready.length > 1 && all(`Approve the ${ready.length} ready`, { reviews: ready })}</Section>
      <WriteError error={changed ? 'A review changed meanwhile; it has been read again.' : write.error} />
      {GROUPS.map((g) => {
        const rs = reviews.filter((r) => r.group === g.key);
        if (!rs.length) return null;
        return (
          <div key={g.key}>
            <h3 className="group">{g.title} <span className="aside">{g.about}</span></h3>
            <div className="card">
              {rs.map((r) => {
                const unsettled = r.threads.open + r.threads.addressed;
                return (
                  <Row
                    key={r.id}
                    to={`reviews/${q(r.id)}`}
                    className="page-row"
                    side={r.approvable && can ? <Act label="Approve" text={`Approve ${r.id}`} busy={write.isPending} go={() => write.mutate({ reviews: [r] })} command="" /> : undefined}
                  >
                    <span className="id">{r.id}</span>
                    <span className="grow">
                      <span className="t">{reviewTitle(r)}</span>
                      <span className="t2">{[r.kind === 'range' ? `range ${r.base}..${r.head}` : reviewOf(r), r.created && `since ${r.created}`, r.in && `in ${r.in}`].filter(Boolean).join(' · ')}</span>
                      {r.signs.length > 0 && <span className="t2">approves {r.signs.join(', ')}</span>}
                      <span className="t2">{r.pre_review ? `pre-reviewed by ${r.pre_review.by}${r.pre_review.current ? '' : ' (new commits since)'}: ${r.pre_review.said}` : 'not pre-reviewed'}</span>
                    </span>
                    <span className="chips">{!r.overview && <Chip is="draft" title="Its author has not said what it is">no overview</Chip>}{unsettled > 0 && <Chip is="open">{plural(unsettled, 'thread')} to settle</Chip>}</span>
                  </Row>
                );
              })}
            </div>
          </div>
        );
      })}
      {pages.length > 0 && (
        <>
          <h3 className="group">
            Pages to approve <span className="aside">No open review covers them.</span>
            {pages.length > 1 && all(`Approve all ${pages.length}`, { pages: pages.map((p) => p.id) })}
          </h3>
          <div className="card">
            {pages.map((p) => (
              <Row key={p.id} to={`p/${p.id}`} className="page-row" side={<Act label="Approve" text={`Approve ${p.id}`} busy={write.isPending} go={can ? () => write.mutate({ pages: [p.id] }) : undefined} command={`yajna approve ${p.id}`} />}>
                <span className="id">{p.id}</span>
                <span className="grow"><span className="t">{p.title}</span></span>
              </Row>
            ))}
          </div>
        </>
      )}
      {decisions.length > 0 && (
        <>
          <h3 className="group">Decisions to answer <span className="aside">Proposed by an agent; your answer puts your name and the date on them.</span></h3>
          <div className="card">
            {decisions.map((d) => (
              <Row key={d.path} to={d.file ? fileTo(d.file) : undefined} className="page-row" side={can ? <Answer d={d} busy={write.isPending} accept={() => write.mutate({ decisions: [d.path] })} /> : <Command>{`yajna adr accept ${d.path}`}</Command>}>
                <span className="id">{d.number}</span>
                <span className="grow">
                  <span className="t">{d.title}</span>
                  <span className="t2">{[d.project, d.date, d.path].filter(Boolean).join(' · ')}</span>
                </span>
              </Row>
            ))}
          </div>
        </>
      )}
    </>
  );
}
