// A diagram the app makes itself, whose nodes can be clicked: the plan of a lesson.

import { useEffect, useMemo, useState, type KeyboardEvent, type MouseEvent } from 'react';
import { Failed } from './parts';
import { useAppearance } from './theme';

/** The node of a flowchart something is in, by its ID in the source. */
const nodeOf = (e: EventTarget) => /flowchart-(.+)-\d+$/.exec((e as Element).closest('g.node')?.id ?? '')?.[1];

/** `source` drawn, the drawing before it kept until the next is there. `onNode` is told the node that was
 * clicked, or chosen with the keyboard. */
export function Diagram({ source, onNode }: { source: string; onNode?: (id: string) => void }) {
  const { dark } = useAppearance();
  const [svg, setSvg] = useState('');
  const [error, setError] = useState<unknown>(null);
  const [again, setAgain] = useState(0);
  useEffect(() => {
    let gone = false;
    import('./mermaid')
      .then((m) => m.svgOf(source))
      .then(
        (s) => {
          if (gone) return;
          const t = document.createElement('template');
          t.innerHTML = s;
          if (onNode) t.content.querySelectorAll('g.node').forEach((n) => { n.setAttribute('tabindex', '0'); n.setAttribute('role', 'button'); });
          setSvg(t.innerHTML);
          setError(null);
        },
        (e) => !gone && setError(e),
      );
    return () => {
      gone = true;
    };
  }, [source, dark, again, !onNode]);
  const inner = useMemo(() => ({ __html: svg }), [svg]);
  const chosen = (e: MouseEvent | KeyboardEvent) => {
    const id = nodeOf(e.target);
    if (id) onNode?.(id);
  };
  if (error) return <><Failed error={error} retry={() => setAgain((n) => n + 1)} /><pre className="quote">{source}</pre></>;
  if (!svg) return <span className="sk line" aria-busy="true" />;
  return <div className="mermaid" onClick={chosen} onKeyDown={(e) => (e.key === 'Enter' || e.key === ' ') && (e.preventDefault(), chosen(e))} dangerouslySetInnerHTML={inner} />;
}
