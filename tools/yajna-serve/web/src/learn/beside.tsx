// What is beside a screen, by its kind (panel.tsx).

import { useEffect } from 'react';
import { useLesson } from '../api';
import { closeBeside, Panel, useBeside } from '../panel';
import { PeekPanel } from '../peek';
import { useRoute } from '../router';
import { goTo, Plan } from './plan';
import { Ask, TangentPanel } from './tangent';

export function Beside() {
  const b = useBeside().at(-1);
  const route = useRoute();
  // what is a lesson's goes with it
  const gone = !!b && b.of !== 'link' && !(route.name === 'lesson' && route.id === b.lesson);
  useEffect(() => {
    if (gone) closeBeside();
  }, [gone]);
  if (!b || gone) return null;
  switch (b.of) {
    case 'link':
      return <PeekPanel to={b.to} />;
    case 'plan':
      return <PlanPanel lesson={b.lesson} />;
    case 'ask':
      return <Ask key={`${b.on}${b.quote}`} lesson={b.lesson} on={b.on} quote={b.quote} />;
    case 'tangent':
      return <TangentPanel key={b.id} id={b.id} lesson={b.lesson} />;
  }
}

function PlanPanel({ lesson }: { lesson: string }) {
  const { data: l } = useLesson(lesson);
  return <Panel title={<b>The plan</b>}><div className="panel-body">{l && <Plan l={l} go={goTo} />}</div></Panel>;
}
