// Lessons (ADR-0062): what somebody asked to understand, those that wait for them first, and the box that
// starts one. *Learn this* on a page, a file or a directory comes here with what it is about.

import { useState } from 'react';
import { useMutation } from '@tanstack/react-query';
import { GraduationCap, X } from 'lucide-react';
import { keys, postJson, queryClient, useInfo, useLessons, writeId, type Lesson, type LessonSummary } from './api';
import { useLessonStream } from './live';
import { Command, Empty, Field, Head, More, Row, Section, States, WriteError } from './parts';
import { navigate } from './router';
import { Shell } from './Shell';
import { Chip, Inline } from './ui';

export function Learn({ search }: { search: URLSearchParams }) {
  const { data: info } = useInfo();
  const list = useLessons();
  useLessonStream(null, () => void queryClient.invalidateQueries({ queryKey: keys.lessons }));
  const page = search.get('page');
  const file = search.get('file');
  return (
    <Shell title="Learn">
      <Head title="Learn">
        <span className="aside">Be taught how this works, a checked step at a time.</span>
      </Head>
      {info?.write ? <Start key={`${page}${file}`} page={page} file={file} /> : info && <Empty>Lessons are started and answered from the address <code>yajna serve --review</code> prints, or with <Command>{'yajna learn start "<what you want to understand>"'}</Command></Empty>}
      <States of={list.items} error={list.error} retry={list.refetch}>
        {(all) => (all.length ? <Lists all={all} /> : <Empty>No lessons yet. Ask about something above, and an agent will teach it to you.</Empty>)}
      </States>
      <More list={list} />
    </Shell>
  );
}

function Lists({ all }: { all: LessonSummary[] }) {
  const over = (l: LessonSummary) => l.stage === 'done' || l.stage === 'abandoned';
  const groups: [string, LessonSummary[]][] = [
    ['Waiting for you', all.filter((l) => l.waits)],
    ['Under way', all.filter((l) => !l.waits && !over(l))],
    ['Over', all.filter(over)],
  ];
  return (
    <>
      {groups.filter(([, of]) => of.length).map(([title, of]) => (
        <div key={title}>
          <Section title={title} n={of.length} />
          <div className="card">
            {of.map((l) => (
              <Row key={l.id} to={`learn/${l.id}`} className="page-row">
                <span className="id">{l.id}</span>
                <span className="grow">
                  <span className="t"><Inline>{l.asks}</Inline></span>
                  {l.found && <span className="t2"><Inline>{l.found}</Inline></span>}
                </span>
                <span className="chips">
                  {l.stale && <Chip is="stale" title="Nothing was said for three days" />}
                  {l.teacher && <TeacherChip l={l} />}
                  <Chip is={l.stage} dot />
                </span>
              </Row>
            ))}
          </div>
        </div>
      ))}
    </>
  );
}

function TeacherChip({ l }: { l: LessonSummary }) {
  const say = { none: 'no teacher', starting: 'being started', writing: 'writing', waiting: null, asks: 'asks to be allowed', away: null, stopped: 'quiet' }[l.teacher!.state];
  return say && <span className={`chip${l.teacher!.state === 'asks' ? ' need' : ''}`} title={l.teacher!.why ?? undefined}>{say}</span>;
}

function Start({ page, file }: { page: string | null; file: string | null }) {
  const [goal, setGoal] = useState('');
  const [write] = useState(writeId);
  const start = useMutation({
    mutationFn: () => postJson<Lesson>('/api/lessons', { id: write, goal, about: page ? [page] : [], files: file ? [file] : [] }),
    onSuccess: (l) => {
      queryClient.setQueryData(keys.lesson(l.id), l);
      void queryClient.invalidateQueries({ queryKey: keys.lessons });
      navigate(`learn/${l.id}`);
    },
  });
  const go = () => goal.trim() && !start.isPending && start.mutate();
  const about = page ?? file;
  return (
    <div className="card pad stack">
      <Field showLabel label="What do you want to understand?" placeholder={about ? 'Why is it so? How does it work? What would break it?' : 'Why is growth fitted in log space?'} rows={2} value={goal} onChange={setGoal} send={go} autoFocus={!!about} />
      <div className="line">
        {about && (
          <span className="chip wraps">
            about {about}
            <button type="button" className="chip-x" onClick={() => navigate('learn', true)} aria-label={`Not about ${about}`}><X size={12} /></button>
          </span>
        )}
        <span className="grow"><WriteError error={start.error} /></span>
        <button type="button" className="btn primary" disabled={!goal.trim() || start.isPending} onClick={go}><GraduationCap size={14} /> Start a lesson</button>
      </div>
    </div>
  );
}

