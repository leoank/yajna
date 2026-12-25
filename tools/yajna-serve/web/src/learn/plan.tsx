// The plan of a lesson as a map: where it is, what is behind and ahead, and the tangents that were put on it.

import { useMemo } from 'react';
import type { Lesson } from '../api';
import { Diagram } from '../diagram';
import { beside, closeBeside } from '../panel';
import { labelOf, TangentLink } from './blocks';

/** The map with what the app knows of it: the station the lesson is on, those ahead fainter, and a branch for
 * each tangent on the plan. */
function sourceOf(l: Lesson): string {
  const plan = l.plan!;
  const ahead = plan.nodes.filter((n) => n !== plan.on && !plan.been.includes(n));
  const out = [plan.map, 'classDef on stroke-width:3px', 'classDef ahead opacity:0.55', 'classDef off stroke-dasharray:4 3'];
  if (plan.on && plan.nodes.includes(plan.on) && l.teacher) out.push(`class ${plan.on} on`);
  if (ahead.length && l.teacher) out.push(`class ${ahead.join(',')} ahead`);
  l.tangents.forEach((t, i) => {
    if (!t.label) return;
    // what mermaid would read as its own is left out of a label
    const node = `tangent_${i}(["${t.label.replace(/["#;`<>]/g, ' ')}"])`;
    const from = l.blocks.find((b) => b.n === t.on)?.node;
    out.push(from && plan.nodes.includes(from) ? `${from} -.- ${node}` : node, `class tangent_${i} off`);
  });
  return out.join('\n');
}

export function Plan({ l, go }: { l: Lesson; go: (node: string) => void }) {
  const source = useMemo(() => l.plan && sourceOf(l), [l.plan, l.tangents, l.teacher === null]);
  const chosen = (id: string) => {
    const at = /^tangent_(\d+)$/.exec(id);
    const t = at && l.tangents[Number(at[1])];
    if (t) beside({ of: 'tangent', lesson: l.id, id: t.id });
    else go(id);
  };
  const { nodes = [], been = [], on = null } = l.plan ?? {};
  const behind = nodes.filter((n) => been.includes(n) && n !== on).length;
  return (
    <div className="stack wide">
      {on && l.teacher && <div><div className="aside">Station {Math.min(behind + 1, nodes.length)} of {nodes.length}</div><b>{labelOf(l, on)}</b></div>}
      {source && <Diagram source={source} onNode={chosen} />}
      {l.tangents.length > 0 && (
        <div className="offs">
          <h3>Tangents</h3>
          {l.tangents.map((t) => <TangentLink key={t.id} t={t} lesson={l} />)}
        </div>
      )}
    </div>
  );
}

/** Go to where a station is taught, out of the plan's sheet if it is open. */
export function goTo(node: string) {
  closeBeside();
  window.dispatchEvent(new CustomEvent('yajna-station', { detail: node }));
}
