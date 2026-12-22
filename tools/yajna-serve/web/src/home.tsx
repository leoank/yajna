// The node's home page (ADR-0049): every notebook on this machine at once. Projects with
// their active phase, what waits for you, the agents at work, and what happened lately;
// each links into its notebook's own app under /n/<namespace>/.

import { useEffect } from 'react';
import { ApiError, useHubNodes, useNodeHome, useNodeWaiting, type NodeHomeData } from './api';
import { base } from './base';
import { Empty, Failed, Sk } from './ui';

/** A node's own path, from wherever the node is served: its root, or `/m/<node>` on a hub. */
const at = (url: string) => `${base}${url}`;

const plural = (n: number, one: string, many = `${one}s`) => `${n} ${n === 1 ? one : many}`;
// a log line's links read as plain IDs here
const plain = (t: string) => t.replace(/\[\[([^\]|]+)(?:\|([^\]]+))?\]\]/g, (_, id, label) => label ?? id);

export function NodeHome() {
  const home = useNodeHome();
  const waiting = useNodeWaiting();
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
              <a key={w.namespace} className="row" href={at(w.url)}>
                <span className="id">{w.namespace}</span>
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
function Home({ d }: { d?: NodeHomeData }) {
  return (
    <>
      <h2 className="section">Projects</h2>
      {!d ? (
        <div className="grid">{[0, 1, 2].map((i) => <div key={i} className="card pad"><Sk w="70%" /></div>)}</div>
      ) : (
        <div className="grid">
          {d.projects.map((p) => (
            <a key={`${p.namespace}/${p.id}`} className="card pad" href={at(p.url)} style={{ color: 'inherit', textDecoration: 'none', display: 'grid', gap: 6 }}>
              <div className="muted" style={{ fontSize: 12 }}>
                {p.namespace} · {p.id} · {p.status}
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
            <a key={`${s.namespace}/${s.id}`} className="row" href={at(s.url)}>
              <span className="grow">
                <div className="t">{s.title}</div>
                <div className="n2">{[s.namespace, s.author, s.started].filter(Boolean).join(' · ')}</div>
              </span>
            </a>
          ))}
          {d.agents.worktrees.map((w) => (
            <a key={w.path} className="row" href={at(`/n/${w.namespace}/changes`)}>
              <span className="grow">
                <div className="t">{w.branch}</div>
                <div className="n2">{w.namespace} · {plural(w.changed, 'uncommitted file')}</div>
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
                <div className="n2">{l.namespace} · {l.date} {l.time} · {l.author}</div>
              </span>
            </div>
          ))}
          {d.recent.commits.slice(0, 8).map((c) => (
            <div key={c.sha} className="row">
              <span className="mono muted">{c.short}</span>
              <span className="grow">
                <div style={{ fontSize: 13.5 }}>{c.subject}</div>
                <div className="n2">{c.namespace} · {new Date(c.time * 1000).toISOString().slice(0, 16).replace('T', ' ')} · {c.author}</div>
              </span>
            </div>
          ))}
        </div>
      )}
    </>
  );
}

/** The hub's home page (ADR-0050): the nodes this device may reach, each with what it may
 * see there. */
export function HubHome() {
  const q = useHubNodes();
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
