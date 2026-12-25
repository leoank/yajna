// What is looked at beside a screen without leaving it: beside it on a desk, a sheet over it on a phone. A
// link that is peeked at, and in a lesson its plan, a question about it and its tangents. What is shown is
// kept while the screen under it changes, but for what belongs to a lesson.

import { useEffect, useRef, useSyncExternalStore, type ReactNode } from 'react';
import { ArrowLeft, X } from 'lucide-react';

export type Beside =
  | { of: 'link'; to: string }
  | { of: 'plan'; lesson: string }
  | { of: 'ask'; lesson: string; on: number; quote: string }
  | { of: 'tangent'; lesson: string; id: string };

let stack: Beside[] = [];
const listeners = new Set<() => void>();
function set(next: Beside[]) {
  stack = next;
  listeners.forEach((f) => f());
}

/** Show something beside the screen; `on` what is there already, the way back is kept. */
export const beside = (b: Beside, on = false) => set(on ? [...stack, b] : [b]);
export const closeBeside = () => stack.length && set([]);
export const useBeside = () => useSyncExternalStore((f) => (listeners.add(f), () => listeners.delete(f)), () => stack);

/** What is beside the screen, `draw` drawing each kind of it. */
export function Panel({ title, action, children }: { title: ReactNode; action?: ReactNode; children: ReactNode }) {
  const all = useBeside();
  const box = useRef<HTMLElement>(null);
  const before = useRef<Element | null>(null);
  useEffect(() => {
    before.current = document.activeElement;
    const key = (e: KeyboardEvent) => {
      if (e.key !== 'Escape' || e.defaultPrevented) return;
      closeBeside();
      if (before.current instanceof HTMLElement) before.current.focus({ preventScroll: true });
    };
    document.addEventListener('keydown', key);
    return () => document.removeEventListener('keydown', key);
  }, []);
  return (
    <>
      <div className="panel-scrim" onClick={closeBeside} />
      <aside className="panel" ref={box} aria-label="Beside">
        <header className="panel-head">
          {all.length > 1 && <button type="button" className="icon-btn" onClick={() => set(all.slice(0, -1))} aria-label="Back"><ArrowLeft size={18} /></button>}
          <div className="grow cut">{title}</div>
          {action}
          <button type="button" className="icon-btn" onClick={closeBeside} aria-label="Close what is beside"><X size={18} /></button>
        </header>
        {children}
      </aside>
    </>
  );
}
