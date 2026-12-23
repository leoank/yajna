// Files (ADR-0028): the notebook's roots as a breadcrumb and a list, a directory a window at a time,
// and a file shown by what it is: markdown rendered, an image, a video, text in a code view that is
// loaded when one is opened.

import { lazy, Suspense, type ReactNode } from 'react';
import { useQueryClient } from '@tanstack/react-query';
import { ArrowRight, ChevronRight, Download, File, FileCode2, Film, Folder, GraduationCap, ImageIcon, Info } from 'lucide-react';
import { keys, rawUrl, useDir, useInfo, useOverview, useProjects, useRendered, useRoots, useStat, type FileEntry, type FileStat } from './api';
import { at, scope } from './base';
import { useLive } from './live';
import { Empty, Head, More, Row, Section, Skeleton, States } from './parts';
import { fileTo, learnTo, Link } from './router';
import { dirty, Shell } from './Shell';
import { Chip, Folders, Html } from './ui';
import { plural } from './words';

const Code = lazy(() => import('./code'));

function size(n?: number) {
  if (n === undefined) return '';
  const u = ['B', 'KB', 'MB', 'GB'];
  const i = Math.min(u.length - 1, n < 1 ? 0 : Math.floor(Math.log2(n) / 10));
  const v = n / 1024 ** i;
  return `${v.toFixed(i && v < 10 ? 1 : 0)} ${u[i]}`;
}

export function Files({ path }: { path: string }) {
  const { data: info } = useInfo();
  const parts = path ? path.split('/') : [];
  const title = parts[parts.length - 1] ?? 'Files';
  const crumbs = path && (
    <>
      <Link to="files">Files</Link>
      {parts.slice(0, -1).map((p, i) => (
        <span key={i} className="crumb"><ChevronRight size={13} /> <Link to={fileTo(parts.slice(0, i + 1).join('/'))}>{p}</Link></span>
      ))}
    </>
  );
  return (
    <Shell title={title}>
      <Head title={title} crumbs={crumbs} />
      {path && info?.write && <div className="line"><Link className="btn small" to={learnTo({ file: path })}><GraduationCap size={13} /> Learn this</Link></div>}
      <NewerElsewhere path={path} />
      {path ? <Entry path={path} /> : <Start />}
    </Shell>
  );
}

/** Under *All projects*, a path in a project's folder that the project's own worktree has newer or
 * uncommitted work in: say so, with a link to the same path there (ADR-0043). */
function NewerElsewhere({ path }: { path: string }) {
  const { data: pj } = useProjects();
  if (scope || !path) return null;
  const p = pj?.projects.find((x) => x.folders.some((f) => path === f.path || path.startsWith(`${f.path}/`)));
  const home = p?.worktrees.find((w) => w.home && !w.current);
  if (!p || !home) return null;
  const more = [home.ahead && `${plural(home.ahead, 'commit')} ahead of this copy`, dirty(home) && `${plural(dirty(home), 'file')} uncommitted`].filter(Boolean);
  return (
    <div className="banner">
      <Info size={15} />
      <span className="grow">{p.title} is worked on in <b>{home.name}</b>{more.length > 0 && `, ${more.join(' and ')}`}.</span>
      <a className="btn small" href={at(p.url, fileTo(path))}>Open it there <ArrowRight size={13} /></a>
    </div>
  );
}

/** Where Files opens (ADR-0043): in a project's scope its folders, under *All projects* each
 * project's folders in its own scope; then the folders the notebook shows whole. */
function Start() {
  const { data: ov } = useOverview();
  const { data: pj } = useProjects();
  const { data: roots, error, refetch } = useRoots();
  const sc = ov?.scope;
  const others = sc ? [] : (pj?.projects ?? []).filter((p) => p.folders.length);
  return (
    <>
      {!!sc?.folders.length && (
        <>
          <Section title={sc.title} />
          <Folders folders={sc.folders} />
        </>
      )}
      {others.length > 0 && (
        <>
          <Section title="By project" />
          <div className="card">
            {others.map((p) => (
              <Row key={p.id} className="with-command">
                <span className="grow">
                  <span className="t">{p.title}</span>
                  <span className="t2">{p.home ?? 'no worktree of its own'}</span>
                </span>
                <span className="chips">
                  {p.folders.map((f) => <a key={f.path} className="chip" href={at(p.url, fileTo(f.path))} title={f.path}><Folder size={12} /> {f.label}</a>)}
                </span>
              </Row>
            ))}
          </div>
        </>
      )}
      <Section title="Everything" />
      <States of={roots} error={error} retry={refetch} skeleton={<Skeleton of="rows" n={3} />}>
        {(all) => (
          <div className="card">
            {all.map((r) => (
              <Row key={r.name} to={r.exists ? fileTo(r.name) : undefined} className={r.exists ? '' : 'off'}>
                <Folder size={16} className="folder-icon" />
                <span className="grow">
                  <span className="t">{r.name}</span>
                  <span className="t2">{r.path}{r.exists ? '' : ' (not on this machine)'}</span>
                </span>
              </Row>
            ))}
          </div>
        )}
      </States>
    </>
  );
}

function Entry({ path }: { path: string }) {
  const { data, error, refetch } = useStat(path);
  const clean = (p: string) => p.replace(/\/$/, '');
  return (
    <States of={data && clean(data.path) === clean(path) ? data : undefined} error={error} retry={refetch} missing={path}>
      {(st) => (st.kind === 'dir' ? <Dir path={path} /> : <FileView st={st} />)}
    </States>
  );
}

const KINDS: [RegExp, ReactNode][] = [
  [/\.(png|jpe?g|gif|svg|webp)$/i, <ImageIcon size={16} className="muted" />],
  [/\.(mp4|m4v|webm|mov|ogv)$/i, <Film size={16} className="muted" />],
  [/\.(md|txt)$/i, <File size={16} className="muted" />],
];
const icon = (e: FileEntry) => (e.kind === 'dir' ? <Folder size={16} className="folder-icon" /> : KINDS.find(([re]) => re.test(e.name))?.[1] ?? <FileCode2 size={16} className="muted" />);

function Dir({ path }: { path: string }) {
  const qc = useQueryClient();
  useLive([path], (c) => c.kind === 'dir' && void qc.invalidateQueries({ queryKey: keys.dir(path) }));
  const list = useDir(path);
  return (
    <>
      <States of={list.items} error={list.error} retry={list.refetch} skeleton={<Skeleton of="rows" n={8} />}>
        {(entries) =>
          entries.length ? (
            <div className="card">
              {entries.map((e) => (
                <Row key={e.name} to={fileTo(`${path}/${e.name}`)}>
                  {icon(e)}
                  <span className="grow t">{e.name}</span>
                  <span className="aside">{e.kind === 'dir' ? '' : size(e.size)}</span>
                </Row>
              ))}
            </div>
          ) : (
            <Empty>An empty directory.</Empty>
          )
        }
      </States>
      <More list={list} label={`More (${list.total - (list.items?.length ?? 0)} left)`} />
    </>
  );
}

/** Text larger than this opens at its end: the last TAIL bytes, followed as it grows. */
const TEXT_CAP = 4 << 20;
const TAIL = 1 << 20;
const LOGS = /\.(log|out|err|jsonl)$/i;

function FileView({ st }: { st: FileStat }) {
  const qc = useQueryClient();
  // the file as it changes on disk: its stat read again, a rendered page rendered again
  const live = useLive([st.path], (c) => {
    if (c.kind !== 'file') return;
    void qc.invalidateQueries({ queryKey: keys.stat(st.path) });
    void qc.invalidateQueries({ queryKey: keys.rendered(st.path) });
  });
  const raw = rawUrl(st.path);
  // another address when the file changed, so the picture is read again
  const now = `${raw}&v=${st.mtime ?? 0}`;
  const big = st.text && (st.size ?? 0) > TEXT_CAP;
  return (
    <>
      <div className="line">
        <span className="chip">{st.mime}</span>
        <span className="aside">{size(st.size)}</span>
        {live === 'live' && <Chip is="done" dot title="Changes on disk show here as they happen">live</Chip>}
        <a className="btn small" href={raw} download><Download size={13} /> Download</a>
      </div>
      {big && <p className="hint">The last {size(TAIL)} of {size(st.size)}, followed as it grows; the download has the whole file.</p>}
      {/\.(md|markdown)$/i.test(st.path) ? <Rendered path={st.path} />
        : st.mime.startsWith('image/') ? <div className="card pad media"><img src={now} alt={st.path} /></div>
        : st.mime.startsWith('video/') ? <div className="card pad media"><video key={st.mtime ?? 0} src={now} controls playsInline preload="metadata" /></div>
        : st.text ? (
          <div className="card code-view">
            <Suspense fallback={<div className="pad"><Skeleton of="text" /></div>}>
              <Code url={raw} path={st.path} size={st.size ?? 0} mtime={st.mtime ?? 0} follow={big || LOGS.test(st.path)} start={big ? (st.size ?? 0) - TAIL : 0} />
            </Suspense>
          </div>
        ) : <Empty>A binary file: it can be downloaded, not shown.</Empty>}
    </>
  );
}

function Rendered({ path }: { path: string }) {
  const { data, error, refetch } = useRendered(path);
  return (
    <div className="card pad">
      <States of={data} error={error} retry={refetch} skeleton={<Skeleton of="text" />}>
        {(d) => <Html html={d.html} dir={path.replace(/\/?[^/]*$/, '')} />}
      </States>
    </div>
  );
}
