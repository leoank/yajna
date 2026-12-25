// How sure somebody is of an answer: a slider that says in words what its number means, and shows that nothing
// was said until it is touched.

import type { CSSProperties } from 'react';

const WORDS: [number, string][] = [[10, 'Guessing'], [35, 'Leaning to it'], [60, 'Fairly sure'], [85, 'Sure'], [100, 'Certain']];
export const sureOf = (n: number) => WORDS.find(([to]) => n <= to)![1];

/** `value` is 0 to 100, -1 before it is said. */
export function Sure({ value, onChange }: { value: number; onChange: (v: number) => void }) {
  const said = value >= 0;
  const say = (e: { currentTarget: HTMLInputElement }) => onChange(Number(e.currentTarget.value));
  return (
    <div className="sure" data-unset={!said || undefined} style={{ '--at': (said ? value : 50) / 100 } as CSSProperties}>
      <label>
        <span className="line"><span className="grow">How sure you are</span><output>{said ? <><b>{sureOf(value)}</b> {value}%</> : 'Not said'}</output></span>
        <input type="range" min={0} max={100} step={5} value={said ? value : 50} aria-valuetext={said ? `${value}%, ${sureOf(value)}` : 'not said'} onChange={say} onPointerUp={say} />
      </label>
      <div className="sure-ends" aria-hidden="true"><span>Guessing</span><span>Certain</span></div>
    </div>
  );
}
