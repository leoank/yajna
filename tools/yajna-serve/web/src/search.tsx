// Search across the notebook (ADR-0041): a box in the sidebar that answers as it is typed
// with the best few pages, and a screen with every page and log line that has the words.

import { useEffect, useRef, useState, type KeyboardEvent as KeyEvent } from 'react';
import { ArrowRight, Search as SearchIcon } from 'lucide-react';
import { prefetchPage, useSearch, type SearchResult } from './api';
import { at, base, scope } from './base';
import { Empty, Head, Section, States } from './parts';
import { navigate, useRoute } from './router';
import { Shell } from './Shell';
import { Log, Marked, PageRow } from './ui';
import { line, plural } from './words';

/** `value`, once it has stopped changing for `ms`. */
function useSettled<T>(value: T, ms = 150): T {
  const [settled, setSettled] = useState(value);
  useEffect(() => {
    const t = setTimeout(() => setSettled(value), ms);
    return () => clearTimeout(t);
  }, [value, ms]);
  return settled;
}

const searchUrl = (text: string) => `search${text.trim() ? `?q=${encodeURIComponent(text.trim())}` : ''}`;

/** The sidebar's box. `/` or ⌘K focuses it; the arrows pick a page and Enter opens it, or
 * the whole list when none is picked. */
export function SearchBox({ onGo }: { onGo: () => void }) {
  const route = useRoute();
  const [text, setText] = useState(route.name === 'search' ? route.q : '');
  const [open, setOpen] = useState(false);
  const [pick, setPick] = useState(-1);
  const input = useRef<HTMLInputElement>(null);
  const settled = useSettled(text);
  const { data, isFetching } = useSearch(open ? settled : '', 6);
  const pages = settled.trim().length >= 2 ? data?.pages ?? [] : [];
  useEffect(() => setPick(-1), [settled]);
  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      const typing = (e.target as HTMLElement | null)?.closest('input, textarea, select, [contenteditable="true"]');
      if ((e.key === 'k' && (e.metaKey || e.ctrlKey)) || (e.key === '/' && !typing && !e.metaKey && !e.ctrlKey && !e.altKey)) {
        e.preventDefault();
        // on a phone the sidebar is a closed drawer: the screen has its own box
        if (input.current && input.current.offsetParent !== null && getComputedStyle(input.current).visibility !== 'hidden' && !window.matchMedia('(max-width: 860px)').matches) {
          input.current.focus();
          input.current.select();
        } else navigate(searchUrl(''));
      }
    };
    document.addEventListener('keydown', key);
    return () => document.removeEventListener('keydown', key);
  }, []);
  const go = (to: string) => {
    setOpen(false);
    input.current?.blur();
    navigate(to);
    onGo();
  };
  const keys = (e: KeyEvent) => {
    if (e.key === 'ArrowDown') {
      e.preventDefault();
      setPick(Math.min(pick + 1, pages.length));
    } else if (e.key === 'ArrowUp') {
      e.preventDefault();
      setPick(Math.max(pick - 1, -1));
    } else if (e.key === 'Enter') {
      e.preventDefault();
      if (pick >= 0 && pick < pages.length) go(`p/${pages[pick].id}`);
      else if (text.trim()) go(searchUrl(text));
    } else if (e.key === 'Escape') {
      setOpen(false);
      input.current?.blur();
    }
  };
  return (
    <div className="search-box" onBlur={(e) => !e.currentTarget.contains(e.relatedTarget as Node) && setOpen(false)}>
      <SearchIcon size={14} className="icon" />
      <input
        ref={input}
        value={text}
        placeholder="Search"
        aria-label="Search the notebook"
        onChange={(e) => {
          setText(e.target.value);
          setOpen(true);
        }}
        onFocus={() => setOpen(true)}
        onKeyDown={keys}
      />
      {!text && <kbd>/</kbd>}
      {open && settled.trim().length >= 2 && data && (
        <div className="menu search-menu" role="listbox">
          {pages.map((p, i) => (
            <a
              key={p.id}
              className="menu-item hit"
              href={`${base}/p/${p.id}`}
              role="option"
              aria-selected={i === pick}
              onMouseEnter={() => prefetchPage(p.id)}
              onMouseDown={(e) => e.preventDefault()}
              onClick={(e) => {
                e.preventDefault();
                go(`p/${p.id}`);
              }}
            >
              <span className="id">{p.id}</span>
              <span className="label">
                <Marked text={line(p)} query={settled} />
              </span>
            </a>
          ))}
          {pages.length === 0 && !isFetching && <div className="menu-item muted">No page has “{settled.trim()}”</div>}
          <a
            className="menu-item all" aria-selected={pick === pages.length}
            href={`${base}/${searchUrl(settled)}`}
            onMouseDown={(e) => e.preventDefault()}
            onClick={(e) => {
              e.preventDefault();
              go(searchUrl(text));
            }}
          >
            <span className="label">Everything with “{settled.trim()}”</span>
            <span className="meta">{data.pages_total + data.log_total}{data.pages_exact && data.log_exact ? '' : '+'}</span>
            <ArrowRight size={13} />
          </a>
        </div>
      )}
    </div>
  );
}

/** The screen: every page with the words, best first, with the passage that has them; then the log
 * lines. The address follows what is typed, so a search can be shared and the back button returns to
 * it. */
export function SearchScreen({ q }: { q: string }) {
  const [text, setText] = useState(q);
  const settled = useSettled(text, 200);
  useEffect(() => {
    if (settled.trim() !== q.trim()) navigate(searchUrl(settled), true);
  }, [settled, q]);
  const { data, error, refetch } = useSearch(settled);
  return (
    <Shell title={q ? `Search: ${q}` : 'Search'}>
      <Head title="Search" />
      <div className="search-box big">
        <SearchIcon size={16} className="icon" />
        <input autoFocus value={text} placeholder="Words in a page's ID, title, tags or text, or in the log" aria-label="Search the notebook" onChange={(e) => setText(e.target.value)} />
      </div>
      {settled.trim().length < 2 ? (
        <Empty>Type at least two characters. Every word has to be in a page for it to show.</Empty>
      ) : (
        <States of={data} error={error} retry={refetch}>
          {(r) => <Results r={r} query={settled} />}
        </States>
      )}
    </Shell>
  );
}

/** In a project's scope, how many more there are in the whole notebook, and a link to them (ADR-0043). */
function Outside({ r, query }: { r: SearchResult; query: string }) {
  const n = (r.outside?.pages ?? 0) + (r.outside?.log ?? 0);
  if (!scope || !n) return null;
  return (
    <div className="banner">
      <SearchIcon size={15} />
      <span className="grow">{plural(n, 'more result')} outside {scope.slug}.</span>
      <a className="btn small" href={at('', searchUrl(query))}>Search all projects <ArrowRight size={13} /></a>
    </div>
  );
}

/** `12`, `50 of 312`, or `50 of 1000+` where the count stopped. */
const counted = (shown: number, total: number, exact: boolean) => (total > shown ? `${shown} of ${total}${exact ? '' : '+'}` : total);

function Results({ r, query }: { r: SearchResult; query: string }) {
  const none = !r.pages_total && !r.log_total;
  return (
    <>
      <Outside r={r} query={query} />
      {none && <Empty>Nothing {scope ? `in ${scope.slug}` : 'in the notebook'} has “{query.trim()}”.</Empty>}
      {r.pages_total > 0 && (
        <>
          <Section title="Pages" n={counted(r.pages.length, r.pages_total, r.pages_exact)} />
          <div className="card">{r.pages.map((p) => <PageRow key={p.id} p={p} mark={query} snippet={p.snippet} />)}</div>
        </>
      )}
      {r.log_total > 0 && (
        <>
          <Section title="Log" n={counted(r.log.length, r.log_total, r.log_exact)} />
          <div className="card pad"><Log lines={r.log} mark={query} /></div>
        </>
      )}
    </>
  );
}
