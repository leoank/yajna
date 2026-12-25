// A file by what it is: markdown rendered, an image, a video, text in a code view that is loaded when one
// is opened. The files view has it, and a peek at a link.

import { lazy, Suspense } from 'react';
import { useQueryClient } from '@tanstack/react-query';
import { Download } from 'lucide-react';
import { keys, rawUrl, useRendered, type FileStat } from './api';
import { useLive } from './live';
import { Empty, Skeleton, States } from './parts';
import type { Lines } from './router';
import { Chip, Html } from './ui';

const Code = lazy(() => import('./code'));

export function size(n?: number) {
  if (n === undefined) return '';
  const u = ['B', 'KB', 'MB', 'GB'];
  const i = Math.min(u.length - 1, n < 1 ? 0 : Math.floor(Math.log2(n) / 10));
  const v = n / 1024 ** i;
  return `${v.toFixed(i && v < 10 ? 1 : 0)} ${u[i]}`;
}

/** Text larger than this opens at its end: the last TAIL bytes, followed as it grows. */
const TEXT_CAP = 4 << 20;
const TAIL = 1 << 20;
const LOGS = /\.(log|out|err|jsonl)$/i;

/** `apart` is for a look at a file beside another screen, which it does not scroll. */
export function FileView({ st, lines, apart }: { st: FileStat; lines?: Lines; apart?: boolean }) {
  const qc = useQueryClient();
  // the file as it changes on disk: its stat read again, a rendered page rendered again
  // one looked at beside a screen is as it was then: a stream each would use a browser's few connections up
  const live = useLive(apart ? [] : [st.path], (c) => {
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
              <Code url={raw} path={st.path} size={st.size ?? 0} mtime={st.mtime ?? 0} apart={apart} follow={!apart && !lines && (big || LOGS.test(st.path))} lines={big ? undefined : lines} start={big ? (st.size ?? 0) - TAIL : 0} />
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
