// The node's home page (ADR-0049): every notebook on this machine at once. Projects with
// their active phase, what waits for you, the agents at work, and what happened lately;
// each links into its notebook's own app under /n/<namespace>/.

import { useEffect } from 'react';
import { useQuery } from '@tanstack/react-query';
import { ApiError, getJson } from './api';
import { base } from './base';
import { Empty, Failed, Sk } from './ui';

interface HomeData {
  notebooks: { namespace: string; shape: string; url: string }[];
  projects: {
    notebook: string;
    id: string;
    title: string | null;
    status: string;
    url: string;
    phase: { id: string; title: string; done: number; total: number; url: string } | null;
  }[];
  recent: {
    log: { notebook: string; date: string; time: string; author: string; text: string }[];
    commits: { notebook: string; commit: string; date: string; author: string; subject: string }[];
  };
  agents: {
    sessions: { notebook: string; id: string; title: string; author: string; started: string; url: string }[];
    worktrees: { notebook: string; branch: string; path: string; changed: number }[];
  };
}
interface Waiting {
  waiting: { notebook: string; merge: number; sign: number; read: number; pages: number; decisions: number; url: string }[];
}

/** A node's own path, from wherever the node is served: its root, or `/m/<node>` on a hub. */
const at = (url: string) => `${base}${url}`;

const plural = (n: number, one: string, many = `${one}s`) => `${n} ${n === 1 ? one : many}`;
// a log line's links read as plain IDs here
const plain = (t: string) => t.replace(/\[\[([^\]|]+)(?:\|([^\]]+))?\]\]/g, (_, id, label) => label ?? id);

export function NodeHome() {
  const home = useQuery({ queryKey: ['node-home'], queryFn: () => getJson<HomeData>('/api/home'), refetchInterval: 30_000 });
  const waiting = useQuery({ queryKey: ['node-waiting'], queryFn: () => getJson<Waiting>('/api/home/waiting'), refetchInterval: 60_000 });
  const d = home.data;
  useEffect(() => {
    document.title = 'This machine · yajna';
  }, []);
  return (
    <div className="node-home" style={{ maxWidth: 1080, margin: '0 auto', padding: '20px 16px 48px' }}>
      <div className="page-head">
        <h1 className="title">This machine</h1>
        <div className="sub" style={{ display: 'flex', gap: 6, flexWrap: 'wrap' }}>
          {d ? d.notebooks.map((n) => (
            <a key={n.namespace} className="chip" href={at(n.url)}>
              {n.namespace}
            </a>
          )) : home.error ? null : <Sk w={240} />}
        </div>
      </div>

      <h2 className="section">Waiting for you</h2>
      {waiting.error && !waiting.data ? (
        <Failed error={waiting.error} retry={() => void waiting.refetch()} />
      ) : !waiting.data ? (
        <div className="card pad"><Sk w="60%" /></div>
      ) : !waiting.data.waiting.length ? (
        <div className="card"><Empty>Nothing waits for you.</Empty></div>
      ) : (
        <div className="card rows">
          {waiting.data.waiting.map((w) => {
            const parts = [
              w.merge && `${plural(w.merge, 'branch', 'branches')} to merge`,
              w.sign && `${plural(w.sign, 'review')} to sign`,
              w.pages && `${plural(w.pages, 'page')} to approve`,
              w.decisions && `${plural(w.decisions, 'decision')} to accept`,
              w.read && `${plural(w.read, 'review')} to read`,
            ].filter(Boolean);
            return (
              <a key={w.notebook} className="row" href={at(w.url)}>
                <span className="id">{w.notebook}</span>
                <span className="grow">{parts.join(' · ')}</span>
              </a>
            );
          })}
        </div>
      )}

      {home.error && !d ? <Failed error={home.error} retry={() => void home.refetch()} /> : <Home d={d} />}
    </div>
  );
}

/** The projects, the agents at work and what happened lately. */
function Home({ d }: { d?: HomeData }) {
  return (
    <>
      <h2 className="section">Projects</h2>
      {!d ? (
        <div className="grid">{[0, 1, 2].map((i) => <div key={i} className="card pad"><Sk w="70%" /></div>)}</div>
      ) : (
        <div className="grid">
          {d.projects.map((p) => (
            <a key={`${p.notebook}/${p.id}`} className="card pad" href={at(p.url)} style={{ color: 'inherit', textDecoration: 'none', display: 'grid', gap: 6 }}>
              <div className="muted" style={{ fontSize: 12 }}>
                {p.notebook} · {p.id} · {p.status}
              </div>
              <div style={{ fontWeight: 600 }}>{p.title ?? p.id}</div>
              {p.phase ? (
                <div style={{ display: 'grid', gap: 4 }}>
                  <div style={{ fontSize: 13 }}>{p.phase.title}</div>
                  {p.phase.total > 0 && (
                    <>
                      <div className="meter"><div style={{ width: `${(100 * p.phase.done) / p.phase.total}%` }} /></div>
                      <div className="muted" style={{ fontSize: 12 }}>{p.phase.done}/{p.phase.total} done</div>
                    </>
                  )}
                </div>
              ) : (
                <div className="muted" style={{ fontSize: 13 }}>No active phase</div>
              )}
            </a>
          ))}
        </div>
      )}

      <h2 className="section">Agents working now</h2>
      {!d ? (
        <div className="card pad"><Sk w="50%" /></div>
      ) : !d.agents.sessions.length && !d.agents.worktrees.length ? (
        <div className="card"><Empty>No agent is at work.</Empty></div>
      ) : (
        <div className="card rows">
          {d.agents.sessions.slice(0, 10).map((s) => (
            <a key={`${s.notebook}/${s.id}`} className="row" href={at(s.url)}>
              <span className="grow">
                <div className="t">{s.title}</div>
                <div className="n2">{[s.notebook, s.author, s.started].filter(Boolean).join(' · ')}</div>
              </span>
            </a>
          ))}
          {d.agents.worktrees.map((w) => (
            <a key={w.path} className="row" href={at(`/n/${w.notebook}/changes`)}>
              <span className="grow">
                <div className="t">{w.branch}</div>
                <div className="n2">{w.notebook} · {plural(w.changed, 'uncommitted file')}</div>
              </span>
            </a>
          ))}
        </div>
      )}

      <h2 className="section">Recently</h2>
      {!d ? (
        <div className="card pad"><Sk w="80%" /></div>
      ) : (
        <div className="card rows">
          {d.recent.log.slice(0, 15).map((l, i) => (
            <div key={i} className="row" style={{ alignItems: 'flex-start' }}>
              <span className="grow">
                <div style={{ fontSize: 13.5 }}>{plain(l.text)}</div>
                <div className="n2">{l.notebook} · {l.date} {l.time} · {l.author}</div>
              </span>
            </div>
          ))}
          {d.recent.commits.slice(0, 8).map((c) => (
            <div key={c.commit} className="row">
              <span className="mono muted">{c.commit.slice(0, 7)}</span>
              <span className="grow">
                <div style={{ fontSize: 13.5 }}>{c.subject}</div>
                <div className="n2">{c.notebook} · {c.date.slice(0, 16).replace('T', ' ')} · {c.author}</div>
              </span>
            </div>
          ))}
        </div>
      )}
    </>
  );
}

interface HubNodes {
  nodes: string[];
  client: string;
  grants: { node: string; notebook: string; access: string }[];
}

/** The hub's home page (ADR-0050): the nodes this device may reach, each with what it may
 * see there. */
export function HubHome() {
  const q = useQuery({ queryKey: ['hub-nodes'], queryFn: () => getJson<HubNodes>('/api/hub/nodes'), refetchInterval: 15_000, retry: false });
  useEffect(() => {
    document.title = 'All machines · yajna';
  }, []);
  const grantsOn = (node: string) =>
    (q.data?.grants ?? []).filter((g) => g.node === '*' || g.node === node).map((g) => `${g.notebook === '*' ? 'every notebook' : g.notebook} (${g.access})`);
  return (
    <div style={{ maxWidth: 1080, margin: '0 auto', padding: '20px 16px 48px' }}>
      <div className="page-head">
        <h1 className="title">All machines</h1>
        <div className="sub">{q.data ? `As ${q.data.client}.` : ''}</div>
      </div>
      {q.error && !(q.error instanceof ApiError && q.error.status === 401) ? (
        <Failed error={q.error} retry={() => void q.refetch()} />
      ) : q.error ? (
        <div className="card">
          <Empty>This hub needs a client token: open the address with <code>?token=</code> that <code>yajna hub token new client</code> printed.</Empty>
        </div>
      ) : !q.data ? (
        <div className="card pad"><Sk w="60%" /></div>
      ) : !q.data.nodes.length ? (
        <div className="card"><Empty>No machine you may reach is linked to this hub.</Empty></div>
      ) : (
        <div className="card rows">
          {q.data.nodes.map((n) => (
            <a key={n} className="row" href={`m/${encodeURIComponent(n)}/`}>
              <span className="grow">
                <div className="t">{n}</div>
                <div className="n2">{grantsOn(n).join(' · ')}</div>
              </span>
            </a>
          ))}
        </div>
      )}
    </div>
  );
}
