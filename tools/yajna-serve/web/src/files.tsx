// Files (ADR-0028): the notebook's roots as a breadcrumb and a list, a directory a window at a time,
// and a file shown by what it is: markdown rendered, an image, a video, text in a code view that is
// loaded when one is opened.

import type { ReactNode } from 'react';
import { useQueryClient } from '@tanstack/react-query';
import { ArrowRight, ChevronRight, File, FileCode2, Film, Folder, GraduationCap, ImageIcon, Info } from 'lucide-react';
import { keys, useDir, useInfo, useOverview, useProjects, useRoots, useStat, type FileEntry } from './api';
import { at, scope } from './base';
import { FileView, size } from './fileview';
import { useLive } from './live';
import { Empty, Head, More, Row, Section, Skeleton, States } from './parts';
import { fileTo, learnTo, linesOf, Link } from './router';
import { dirty, Shell } from './Shell';
import { Folders } from './ui';
import { plural } from './words';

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
      {(st) => (st.kind === 'dir' ? <Dir path={path} /> : <FileView st={st} lines={linesOf(location.hash)} />)}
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
