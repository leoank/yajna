// Live updates (docs/files-viewer.md 5.5): an event stream naming what is open, so a file
// that grows or a directory that changes shows it without a reload. The server watches,
// or polls on network disks, and sends each path's state again when the stream reconnects.

import { useEffect, useRef, useState } from 'react';
import type { Teacher } from './api';
import { base } from './base';

export interface Change {
  path: string;
  kind: 'file' | 'dir';
  exists: boolean;
  size?: number;
  mtime?: number;
}

/** Where a lesson stands, as the stream says it. */
export interface LessonState {
  id: string;
  /** of a tangent, its lesson: following a lesson brings its tangents */
  parent: string | null;
  n: number;
  waits: boolean;
  /** changes when something is said in one of its tangents */
  beside: number;
  teacher: Teacher | null;
}

/** Follow one lesson, or every one without an ID. */
export function useLessonStream(id: string | null, on: (s: LessonState) => void) {
  const latest = useRef(on);
  latest.current = on;
  useEffect(() => {
    const es = new EventSource(`${base}/api/events?${id ? `lesson=${encodeURIComponent(id)}` : 'lessons=1'}`);
    es.addEventListener('lesson', (e) => latest.current(JSON.parse((e as MessageEvent).data) as LessonState));
    return () => es.close();
  }, [id]);
}

export type LiveState = 'live' | 'connecting' | 'off';

/** Follow `paths`; `onChange` hears each change. */
export function useLive(paths: string[], onChange: (c: Change) => void): LiveState {
  const [state, setState] = useState<LiveState>('connecting');
  const key = paths.join('\n');
  useEffect(() => {
    if (!paths.length) return setState('off');
    const query = paths.map((p) => `watch=${encodeURIComponent(p)}`).join('&');
    const es = new EventSource(`${base}/api/events?${query}`);
    setState('connecting');
    es.addEventListener('open', () => setState('live'));
    es.addEventListener('error', () => setState('connecting'));
    es.addEventListener('change', (e) => onChange(JSON.parse((e as MessageEvent).data) as Change));
    return () => es.close();
  }, [key]);
  return state;
}
