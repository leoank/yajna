// The notebook's screens: the overview, a project's home, a page of any type, a type's list, the log
// and the tasks. Each draws what it has at once and skeletons for what it has not.

import { useState, type ReactElement } from 'react';
import { useMutation, useQueryClient } from '@tanstack/react-query';
import { ArrowRight, Check, FileCode2, GitBranch, GraduationCap, Info } from 'lucide-react';
import { ApiError, keys, postJson, useInfo, useList, useLog, useOverview, usePage, useProjects, useTasks, writeId, type Overview as OverviewData, type Page, type ProjectScope, type Task } from './api';
import { at, scope } from './base';
import { Command, Empty, Field, Head, More, NotFound, Row, Section, Segmented, Sk, Skeleton, States, WriteError } from './parts';
import { fileTo, learnTo, Link } from './router';
import { dirty, Shell, useShown } from './Shell';
import { Folders, Html, Inline, Log, Meter, PageLink, PageRow, Status } from './ui';
import { line, plural, typeLabel } from './words';

export function Overview() {
  const { data, error, refetch } = useOverview();
  return data?.scope ? <ProjectHome data={data} /> : <LabOverview data={data} error={error} refetch={refetch} />;
}

/** Where a project is worked on, how far ahead of the served checkout, and what is uncommitted there. */
function Where({ p }: { p?: ProjectScope }) {
  const home = p?.worktrees.find((w) => w.home);
  if (!home) return null;
  const bits = [home.name, home.ahead && `${plural(home.ahead, 'commit')} ahead`, dirty(home) && `${dirty(home)} uncommitted`].filter(Boolean);
  return (
    <span className="where" title="The worktree this project is worked on in">
      <GitBranch size={12} /> <span className="cut">{bits.join(' · ')}</span>
    </span>
  );
}

function ProjectCard({ p, sc }: { p: OverviewData['projects'][number]; sc?: ProjectScope }) {
  const ph = p.phases;
  const body = (
    <>
      <span className="line">
        <span className="id grow">{p.id}</span>
        {p.needs > 0 && <span className="chip need" title="Draft conclusions and pages waiting for your approval">{p.needs} waiting for you</span>}
        <Status s={p.status} />
      </span>
      <span className="card-title">{p.title}</span>
      <span className="aside">{[plural(p.experiments, 'experiment'), plural(p.runs, 'run'), ph.total && `${ph.done} of ${plural(ph.total, 'phase')} done`].filter(Boolean).join(' · ')}</span>
      <Meter done={ph.done} total={ph.total} what="phase" />
      {ph.active && <span className="t2">Now: {ph.active.title}</span>}
      <Where p={sc} />
    </>
  );
  // a lab's project opens as its scope (ADR-0043), else as its page
  return sc ? <a href={at(sc.url)} className="card pad project">{body}</a> : <PageLink id={p.id} className="card pad project">{body}</PageLink>;
}

function LabOverview({ data, error, refetch }: { data?: OverviewData; error: Error | null; refetch: () => void }) {
  const { data: pj } = useProjects();
  return (
    <Shell title="Overview">
      <Head title={data ? data.namespace ?? 'Notebook' : <Sk px={220} kind="title" />}>
        <span className="aside">{data ? `${plural(data.projects.length, 'project')} · ${plural(data.tasks_open, 'open task')}` : <Sk px={180} />}</span>
      </Head>
      <States of={data} error={error} retry={refetch}>
        {(d) => (
          <>
            <Section title="Projects" />
            {d.projects.length ? (
              <div className="grid">{d.projects.map((p) => <ProjectCard key={p.id} p={p} sc={pj?.projects.find((x) => x.id === p.id)} />)}</div>
            ) : (
              <Empty>No projects yet. <code>yajna new project "…"</code> makes one.</Empty>
            )}
            <Recently lines={d.recent} />
          </>
        )}
      </States>
    </Shell>
  );
}

function Recently({ lines }: { lines: OverviewData['recent'] }) {
  return (
    <>
      <Section title="Recently" />
      {lines.length ? <div className="card pad"><Log lines={lines} /></div> : <Empty>Nothing logged yet. <code>yajna log "…"</code> writes the first line.</Empty>}
    </>
  );
}

/** A project's home in its scope (ADR-0043): the project, what waits for you, its folders, what is
 * uncommitted, its latest lines. */
function ProjectHome({ data }: { data: OverviewData }) {
  const sc = data.scope!;
  const card = data.projects[0];
  const { data: pj } = useProjects();
  const shown = useShown();
  const needs = data.needs ?? [];
  const ph = card?.phases;
  return (
    <Shell title={sc.title}>
      <Head title={sc.title} crumbs={<><span className="type">project</span> <span className="id">{sc.id}</span></>}>
        {card && <Status s={card.status} />}
        <Where p={pj?.projects.find((p) => p.id === sc.id)} />
        <PageLink id={sc.id} className="btn small">Project page <ArrowRight size={13} /></PageLink>
      </Head>
      {card && (
        <div className="card pad stack">
          <div className="line loose">
            <Link to="c/experiment">{plural(card.experiments, 'experiment')}</Link>
            <Link to="c/run">{plural(card.runs, 'run')}</Link>
            <Link to="tasks">{plural(data.tasks_open, 'open task')}</Link>
            {shown && <Link to="changes">{dirty(shown)} uncommitted in {shown.name}</Link>}
          </div>
          <Meter done={ph.done} total={ph.total} what="phase" />
          {ph.total > 0 && (
            <span className="t2">
              {ph.done} of {plural(ph.total, 'phase')} done{ph.active && <> · now <PageLink id={ph.active.id}>{ph.active.title}</PageLink></>}
            </span>
          )}
        </div>
      )}
      <Section title="Waiting for you" n={needs.length || undefined} />
      {needs.length ? (
        <div className="card">
          {needs.map((n) => (
            <Row key={n.id} to={`p/${n.id}`} className="page-row">
              <span className="id">{n.id}</span>
              <span className="grow"><span className="t"><Inline>{line(n)}</Inline></span></span>
              <span className="chips"><span className="chip need">{n.why}</span></span>
            </Row>
          ))}
        </div>
      ) : (
        <Empty>Nothing waits for you: no draft conclusions, no pages to approve.</Empty>
      )}
      {sc.folders.length > 0 && (
        <>
          <Section title="Folders" />
          <Folders folders={sc.folders} />
        </>
      )}
      <Recently lines={data.recent} />
    </Shell>
  );
}

// --- a page --------------------------------------------------------------------------------

function Problems({ p }: { p: Page }) {
  if (!p.problems?.length) return null;
  return (
    <div className="card pad problems">
      <b>{plural(p.problems.length, 'problem')}, as yajna validate says</b>
      <ul>{p.problems.map((m, i) => <li key={i}>{m}</li>)}</ul>
    </div>
  );
}

function Fields({ p }: { p: Page }) {
  const value = (f: Page['fields'][number]) => {
    if (f.file) return <Link to={fileTo(f.file)}><FileCode2 size={13} /> {f.value}</Link>;
    if (['asks', 'found'].includes(f.key)) return <Inline>{f.value}</Inline>;
    // the IDs in it as links, the rest as text
    const parts: (string | ReactElement)[] = [];
    let rest = f.value;
    for (const id of f.ids) {
      const at = rest.indexOf(id);
      if (at < 0) continue;
      parts.push(rest.slice(0, at), <PageLink key={id + parts.length} id={id} />);
      rest = rest.slice(at + id.length);
    }
    return [...parts, rest];
  };
  const shown = p.fields.filter((f) => !['status', 'outcome', 'project', 'experiment'].includes(f.key));
  if (!shown.length) return null;
  return (
    <details className="card pad" open={p.type !== 'project'}>
      <summary>Details</summary>
      <dl className="fields">
        {shown.map((f) => (
          <div key={f.key}>
            <dt>{f.key.replace(/_/g, ' ')}</dt>
            <dd>{value(f)}</dd>
          </div>
        ))}
      </dl>
    </details>
  );
}

function Runs({ p }: { p: Page }) {
  const r = p.runs;
  if (!r?.rows.length) return null;
  return (
    <>
      <Section title="Runs" n={p.runs_total ?? r.rows.length} />
      <div className="card table-wrap">
        <table className="data">
          <thead>
            <tr>
              <th>Run</th>
              <th>Status</th>
              <th>In short</th>
              {r.columns.map((c) => <th key={c}>{c}</th>)}
            </tr>
          </thead>
          <tbody>
            {r.rows.map((row) => (
              <tr key={row.id}>
                <td><PageLink id={row.id} className="id" /></td>
                <td><Status s={row.status} /></td>
                <td>{row.note ? <Inline>{row.note}</Inline> : <span className="muted">{row.finished?.slice(0, 16).replace('T', ' ')}</span>}</td>
                {r.columns.map((c) => <td key={c} className="num">{row.metrics[c] ?? ''}</td>)}
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </>
  );
}

/** A page waiting for a human (`review: pending`), approved from here where this viewer writes, as
 * `yajna approve` approves it. */
function Approve({ page }: { page: Page }) {
  const qc = useQueryClient();
  const { data: info } = useInfo();
  const approve = useMutation({
    mutationFn: () => postJson('/api/approve', { ids: [page.id] }),
    onSettled: () => {
      void qc.invalidateQueries({ queryKey: keys.page(page.id) });
      void qc.invalidateQueries({ queryKey: keys.inbox });
    },
  });
  if (!page.fields.some((f) => f.key === 'review' && f.value === 'pending')) return null;
  return (
    <div className="banner with-command">
      <Info size={15} />
      <span className="grow">
        {page.draft ? 'An agent concluded this; the conclusion is a draft until you approve it.' : 'This page waits for your approval.'} <WriteError error={approve.error} />
      </span>
      {info?.review ? (
        <button type="button" className="btn primary" disabled={approve.isPending} onClick={() => approve.mutate()}>
          <Check size={14} /> Approve
        </button>
      ) : (
        <Command>{`yajna approve ${page.id}`}</Command>
      )}
    </div>
  );
}

/** Under the served checkout, a page of a project worked on in a worktree ahead of it is an old copy
 * (ADR-0043). */
function OldCopy({ page }: { page: Page }) {
  const { data: pj } = useProjects();
  const p = !scope && page.project ? pj?.projects.find((x) => x.id === page.project) : undefined;
  const home = p?.worktrees.find((w) => w.home && !w.current && (w.ahead ?? 0) > 0);
  if (!p || !home) return null;
  return (
    <div className="banner">
      <Info size={15} />
      <span className="grow">
        {p.title} is worked on in <b>{home.name}</b>, {plural(home.ahead!, 'commit')} ahead of this copy.
      </span>
      <a className="btn small" href={at(p.url, `p/${page.id}`)}>Open the current one <ArrowRight size={13} /></a>
    </div>
  );
}

export function PageView({ id }: { id: string }) {
  const { data, error, refetch } = usePage(id);
  // the page before this one is kept while this one is read; it is not this one
  const p = data?.id === id ? data : undefined;
  return (
    <Shell title={p ? line({ ...p, asks: p.title === p.id ? p.asks : undefined }) : id}>
      <States of={p} error={error} retry={refetch} skeleton={<Skeleton of="page" />} missing={id}>
        {(p) => <PageBody p={p} />}
      </States>
    </Shell>
  );
}

function PageBody({ p }: { p: Page }) {
  const { data: info } = useInfo();
  const [tab, setTab] = useState<'page' | 'tree'>('page');
  // a run has no title of its own: what it tried is its name
  const title = p.title === p.id ? p.asks ?? p.id : p.title;
  const lists = { Progress: !!p.phases?.length, Experiments: !!p.experiments?.length, Runs: !!p.runs?.rows.length };
  return (
    <>
      <Head
        title={<Inline>{title}</Inline>}
        crumbs={
          <>
            {p.project && p.project !== p.id && <><PageLink id={p.project} /> <span>/</span></>}
            {p.experiment && <><PageLink id={p.experiment} /> <span>/</span></>}
            <span className="type">{typeLabel(p.type)}</span>
            <span className="id">{p.id}</span>
          </>
        }
      >
        <Status s={p.status} outcome={p.outcome} draft={p.draft} />
        {p.kind && <span className="chip">{p.kind}</span>}
        {!!p.items?.total && <span className="chip">{p.items.done} of {p.items.total} done</span>}
        {p.tags.map((t) => <span key={t} className="chip">#{t}</span>)}
        <span className="aside">{[p.created, p.author].filter(Boolean).join(' · ')}</span>
        {p.type === 'lesson' ? (
          <Link className="btn small" to={`learn/${p.id}`}><GraduationCap size={13} /> Open the lesson</Link>
        ) : (
          info?.write && <Link className="btn small" to={learnTo({ page: p.id })}><GraduationCap size={13} /> Learn this</Link>
        )}
      </Head>
      <Approve page={p} />
      <OldCopy page={p} />
      {p.tree && <Segmented label="Show" options={[{ value: 'page', label: 'Page' }, { value: 'tree', label: 'Experiment tree' }]} value={tab} onChange={setTab} />}
      {tab === 'tree' && p.tree ? (
        <div className="card tree"><Html html={p.tree} className="" /></div>
      ) : (
        <>
          <Problems p={p} />
          <Fields p={p} />
          {!!p.phases?.length && (
            <>
              <Section title="Phases" n={p.phases_total ?? p.phases.length} />
              <div className="card">
                {p.phases.map((ph) => (
                  <Row key={ph.id} to={`p/${ph.id}`} className="page-row">
                    <span className="id">{ph.id}</span>
                    <span className="grow">
                      <span className="t">{ph.title}</span>
                      <Meter done={ph.items.done} total={ph.items.total} what="item" />
                    </span>
                    <span className="chips"><Status s={ph.status} /></span>
                  </Row>
                ))}
              </div>
            </>
          )}
          <div className="card pad body">
            <Html html={p.html} dir={p.dir ?? undefined} fold={Object.entries(lists).filter(([, shown]) => shown).map(([name]) => name)} />
          </div>
          {!!p.experiments?.length && (
            <>
              <Section title="Experiments" n={p.experiments_total ?? p.experiments.length} />
              <div className="card">{p.experiments.map((e) => <PageRow key={e.id} p={e} />)}</div>
            </>
          )}
          <Runs p={p} />
          {p.backlinks.length > 0 && (
            <>
              <Section title="Linked from" n={p.backlinks_total ?? p.backlinks.length} />
              <div className="card">{p.backlinks.map((b) => <PageRow key={b.id} p={b} />)}</div>
            </>
          )}
          {p.log.length > 0 && (
            <>
              <Section title="Log" n={(p.log_total ?? 0) > p.log.length ? `latest ${p.log.length} of ${p.log_total}` : undefined} />
              <div className="card pad"><Log lines={p.log} /></div>
            </>
          )}
          <p className="aside">{p.path}</p>
        </>
      )}
    </>
  );
}

// --- lists ---------------------------------------------------------------------------------

export function Collection({ type }: { type: string }) {
  const list = useList(type);
  const { data: ov } = useOverview();
  const [filter, setFilter] = useState('');
  const label = ov?.collections.find((c) => c.type === type)?.label ?? typeLabel(type);
  const has = (s: string) => s.toLowerCase().includes(filter.trim().toLowerCase());
  return (
    <Shell title={label}>
      <Head title={label}>
        <span className="aside">{list.items ? plural(list.total, 'page') : <Sk px={80} />}</span>
      </Head>
      <Field label="Filter" placeholder={list.hasMore ? 'Filter the pages shown; search finds them all' : 'Filter by ID, title or line'} value={filter} onChange={setFilter} />
      <States of={list.items} error={list.error} retry={list.refetch}>
        {(all) => {
          const shown = all.filter((p) => has(`${p.id} ${p.title} ${p.note ?? ''} ${p.asks ?? ''} ${p.found ?? ''}`));
          if (shown.length) return <div className="card">{shown.map((p) => <PageRow key={p.id} p={p} />)}</div>;
          return <Empty>{all.length ? `None of these has “${filter.trim()}”.` : <>No pages of this type yet. <code>yajna new {type}</code> makes one.</>}</Empty>;
        }}
      </States>
      <More list={list} />
    </Shell>
  );
}

/** A box that writes a log line or a todo (ADR-0045), where the server allows writes. Each line of
 * the text is one entry; Enter sends, Shift+Enter starts another line. In a project's scope the
 * server tags what is written with the project. */
function Composer({ url, label, placeholder, action, done }: { url: string; label: string; placeholder: string; action: string; done: string }) {
  const { data: info } = useInfo();
  const qc = useQueryClient();
  const [text, setText] = useState('');
  const [said, setSaid] = useState('');
  const write = useMutation({
    // the same id on every retry: a write the server already applied is not applied again
    mutationFn: (body: { id: string; text: string }) => postJson<unknown>(url, body),
    // a lost answer or a server error is retried; a refusal is not
    retry: (n, e) => n < 3 && !(e instanceof ApiError && e.status >= 400 && e.status < 500),
    onSuccess: () => {
      setText('');
      setSaid(done);
      void qc.invalidateQueries();
    },
  });
  // what was typed stays to be copied when the server refuses it
  if (!info?.write && !text) return null;
  const send = () => {
    const t = text.trim();
    if (!t || write.isPending || !info?.write) return;
    setSaid('');
    write.mutate({ id: writeId(), text: t });
  };
  return (
    <div className="card pad stack composer">
      <Field label={label} rows={2} enterSends placeholder={placeholder} value={text} onChange={setText} send={send} />
      <div className="line">
        <span className="aside grow" role="status">{write.isError ? <WriteError error={write.error} /> : write.isPending ? 'Writing…' : said}</span>
        <button type="button" className="btn primary" disabled={!text.trim() || write.isPending || !info?.write} onClick={send}>
          {action}
        </button>
      </div>
    </div>
  );
}

export function LogScreen() {
  const list = useLog();
  return (
    <Shell title="Log">
      <Head title="Log" />
      <Composer url="/api/log" label="A log line" placeholder="What you did or found; link pages as [[ID]]" action="Log it" done="Logged." />
      <States of={list.items} error={list.error} retry={list.refetch}>
        {(lines) => (lines.length ? <div className="card pad"><Log lines={lines} /></div> : <Empty>Nothing logged yet. <code>yajna log "…"</code> writes the first line.</Empty>)}
      </States>
      <More list={list} label="Older" />
    </Shell>
  );
}

export function Tasks() {
  const [show, setShow] = useState<'open' | 'all'>('open');
  const list = useTasks(show === 'all');
  return (
    <Shell title="Tasks">
      <Head title="Tasks">
        <Segmented label="Which tasks" options={[{ value: 'open', label: 'Open' }, { value: 'all', label: 'All' }]} value={show} onChange={setShow} />
      </Head>
      <Composer url="/api/tasks" label="A todo" placeholder="Something to do; due:2026-12-01 and p:1 work as in yajna todo" action="Add" done="Added to notes/tasks.md." />
      <States of={list.items} error={list.error} retry={list.refetch}>
        {(tasks) => {
          if (!tasks.length) return <Empty>{show === 'open' ? 'No open tasks.' : <>No tasks yet: a checkbox on any page is one, and <code>yajna todo "…"</code> adds one.</>}</Empty>;
          const of = (t: Task) => t.page?.id ?? t.path;
          return [...new Set(tasks.map(of))].map((k) => {
            const ts = tasks.filter((t) => of(t) === k);
            const page = ts[0].page;
            return (
              <div key={k}>
                <h2 className="group">{page ? <PageLink id={page.id}><Inline>{line(page)}</Inline></PageLink> : k}</h2>
                <div className="card">
                  {ts.map((t, i) => (
                    <Row key={i}>
                      <input type="checkbox" checked={t.done} readOnly disabled aria-label={t.done ? 'done' : 'open'} />
                      <Html html={t.html} className="grow" />
                      {t.section && <span className="aside">{t.section}</span>}
                    </Row>
                  ))}
                </div>
              </div>
            );
          });
        }}
      </States>
      <More list={list} />
    </Shell>
  );
}

export const Missing = ({ path }: { path: string }) => (
  <Shell title="Not found">
    <NotFound what={path} />
  </Shell>
);
