// The home page of a node (ADR-0049): every notebook on its machine at once, the projects with their
// active phase, what waits for you, the agents at work and what happened lately, each a link into its
// notebook's own app under /n/<namespace>/. And of a hub (ADR-0050): the machines this device may reach.

import { useEffect, type ReactNode } from 'react';
import { ApiError, useHubNodes, useNodeHome, useNodeWaiting, type NodeHomeData, type NodeWaiting } from './api';
import { base, hubBase } from './base';
import { Empty, Head, Row, Section, Skeleton, States } from './parts';
import { Inline, Meter } from './ui';
import { fullTime, plural, when } from './words';

/** A node's own path, from wherever the node is served: its root, or `/m/<node>` on a hub. */
const at = (url: string) => `${base}${url}`;

function Front({ title, crumbs, under, children }: { title: string; crumbs?: ReactNode; under?: ReactNode; children: ReactNode }) {
  useEffect(() => {
    document.title = `${title} · yajna`;
  }, [title]);
  return (
    <main className="content">
      <Head title={title} crumbs={crumbs}>{under}</Head>
      {children}
    </main>
  );
}

const waits = (w: NodeWaiting['waiting'][number]) =>
  [
    w.merge && `${plural(w.merge, 'branch', 'branches')} to merge`,
    w.sign && `${plural(w.sign, 'review')} to approve`,
    w.pages && `${plural(w.pages, 'page')} to approve`,
    w.decisions && `${plural(w.decisions, 'decision')} to accept`,
    w.read && `${plural(w.read, 'review')} to read`,
  ].filter(Boolean).join(' · ');

export function NodeHome() {
  const home = useNodeHome();
  const waiting = useNodeWaiting();
  return (
    <Front title="This machine" crumbs={hubBase !== null && <a href={`${hubBase}/`}>All machines</a>} under={home.data?.notebooks.map((n) => <a key={n.namespace} className="chip" href={at(n.url)}>{n.namespace}</a>)}>
      <Section title="Waiting for you" />
      <States of={waiting.data?.waiting} error={waiting.error} retry={waiting.refetch} skeleton={<Skeleton of="rows" n={2} />}>
        {(all) =>
          all.length ? (
            <div className="card">
              {all.map((w) => (
                <Row key={w.namespace} href={at(w.url)}>
                  <span className="t">{w.namespace}</span>
                  <span className="grow aside">{waits(w)}</span>
                </Row>
              ))}
            </div>
          ) : (
            <Empty>Nothing waits for you.</Empty>
          )
        }
      </States>
      <States of={home.data} error={home.error} retry={home.refetch}>
        {(d) => <Machine d={d} />}
      </States>
    </Front>
  );
}

/** The projects, the agents at work and what happened lately. */
function Machine({ d }: { d: NodeHomeData }) {
  const { sessions, worktrees } = d.agents;
  // log lines and commits as one list, newest first
  const lately = [
    ...d.recent.log.map((l) => ({ key: `${l.namespace}${l.date}${l.time}${l.text}`, at: `${l.date} ${l.time}`, title: undefined, text: l.text, who: [l.namespace, l.author] })),
    ...d.recent.commits.map((c) => ({ key: c.sha, at: fullTime(c.time), title: when(c.time), text: c.subject, who: [c.namespace, c.author, c.short] })),
  ].sort((a, b) => b.at.localeCompare(a.at)).slice(0, 20);
  return (
    <>
      <Section title="Projects" />
      {d.projects.length ? (
        <div className="grid">
          {d.projects.map((p) => (
            <a key={`${p.namespace}/${p.id}`} className="card pad project" href={at(p.url)}>
              <span className="aside">{p.namespace} · {p.id} · {p.status}</span>
              <span className="card-title">{p.title ?? p.id}</span>
              {p.phase ? (
                <>
                  <span className="t2">Now: {p.phase.title}</span>
                  <Meter done={p.phase.done} total={p.phase.total} what="item" />
                </>
              ) : (
                <span className="t2">No active phase</span>
              )}
            </a>
          ))}
        </div>
      ) : (
        <Empty>No projects yet. <code>yajna new project "…"</code> makes one in a notebook.</Empty>
      )}
      <Section title="Agents at work" />
      {sessions.length + worktrees.length ? (
        <div className="card">
          {sessions.slice(0, 10).map((s) => (
            <Row key={`${s.namespace}/${s.id}`} href={at(s.url)}>
              <span className="grow">
                <span className="t">{s.title}</span>
                <span className="t2">{[s.namespace, s.author, s.started?.slice(0, 16).replace('T', ' ')].filter(Boolean).join(' · ')}</span>
              </span>
            </Row>
          ))}
          {worktrees.map((w) => (
            <Row key={w.path} href={at(`/n/${w.namespace}/changes`)}>
              <span className="grow">
                <span className="t">{w.branch}</span>
                <span className="t2">{w.namespace} · {plural(w.changed, 'uncommitted file')}</span>
              </span>
            </Row>
          ))}
        </div>
      ) : (
        <Empty>No agent is at work.</Empty>
      )}
      <Section title="Recently" />
      {lately.length ? (
        <div className="card">
          {lately.map((l) => (
            <Row key={l.key}>
              <span className="grow">
                <span className="said"><Inline>{l.text}</Inline></span>
                <span className="t2">{l.at} · {l.who.join(' · ')}</span>
              </span>
            </Row>
          ))}
        </div>
      ) : (
        <Empty>Nothing logged or committed yet.</Empty>
      )}
    </>
  );
}

/** A hub's home: the nodes this device may reach, each with what it may see there. */
export function HubHome() {
  const { data, error, refetch } = useHubNodes();
  const grantsOn = (node: string) =>
    (data?.grants ?? []).filter((g) => g.node === '*' || g.node === node).map((g) => `${g.notebook === '*' ? 'every notebook' : g.notebook} (${g.access})`);
  const stranger = error instanceof ApiError && error.status === 401;
  return (
    <Front title="All machines" under={data && <span className="aside">As {data.client}.</span>}>
      {stranger && !data ? (
        <Empty>This hub needs a client's token: open the address with <code>?token=</code> that <code>yajna hub token new client</code> printed.</Empty>
      ) : (
        <States of={data?.nodes} error={error} retry={refetch} skeleton={<Skeleton of="rows" n={2} />}>
          {(nodes) =>
            nodes.length ? (
              <div className="card">
                {nodes.map((n) => (
                  <Row key={n} href={`m/${encodeURIComponent(n)}/`}>
                    <span className="grow">
                      <span className="t">{n}</span>
                      <span className="t2">{grantsOn(n).join(' · ')}</span>
                    </span>
                  </Row>
                ))}
              </div>
            ) : (
              <Empty>No machine you may reach is linked to this hub. <code>yajna node run --hub</code> links one.</Empty>
            )
          }
        </States>
      )}
    </Front>
  );
}
