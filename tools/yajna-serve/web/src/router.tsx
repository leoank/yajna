// A small router over the History API, relative to the app's base: the app has a handful
// of routes and must work under any prefix, which needs nothing bigger.

import { createContext, useContext, useEffect, useState, type AnchorHTMLAttributes, type MouseEvent, type ReactNode } from 'react';
import { base } from './base';

export type Route =
  | { name: 'home' }
  | { name: 'page'; id: string }
  | { name: 'collection'; type: string }
  | { name: 'log' }
  | { name: 'tasks' }
  | { name: 'reviews' }
  | { name: 'review'; id: string; search: URLSearchParams }
  | { name: 'learn'; search: URLSearchParams }
  | { name: 'lesson'; id: string }
  | { name: 'changes'; search: URLSearchParams }
  | { name: 'files'; path: string }
  | { name: 'search'; q: string }
  | { name: 'missing'; path: string };

/** The address of a file or directory, `<root>/<path>`, in the files view: each part encoded, for a
 * name may hold a `%`, a `#` or a `?`. */
export const fileTo = (path: string) => `files/${path.split('/').map(encodeURIComponent).join('/')}`;

/** Where a lesson is started about a page, by its ID, or a file or directory, by its path in the files view. */
export const learnTo = (about: { page: string } | { file: string }) => `learn?${new URLSearchParams(about)}`;

/** The route of a path relative to the base, `p/EXP-…`; one that does not decode names nothing. */
export function parse(rel: string, search = ''): Route {
  const path = rel.replace(/^\/+/, '');
  const [head, ...rest] = path.split('/');
  let tail: string;
  try {
    tail = decodeURIComponent(rest.join('/'));
  } catch {
    return { name: 'missing', path };
  }
  switch (head) {
    case '':
      return { name: 'home' };
    case 'p':
      return tail ? { name: 'page', id: tail } : { name: 'home' };
    case 'c':
      return { name: 'collection', type: tail };
    case 'log':
      return { name: 'log' };
    case 'tasks':
      return { name: 'tasks' };
    case 'reviews':
      return tail ? { name: 'review', id: tail, search: new URLSearchParams(search) } : { name: 'reviews' };
    case 'learn':
      return tail ? { name: 'lesson', id: tail } : { name: 'learn', search: new URLSearchParams(search) };
    case 'changes':
      return { name: 'changes', search: new URLSearchParams(search) };
    case 'files':
      return { name: 'files', path: tail };
    case 'search':
      return { name: 'search', q: new URLSearchParams(search).get('q') ?? '' };
    default:
      return { name: 'missing', path };
  }
}

/** The address this page was loaded at, when the server said nothing is there. */
const nowhere = 'missing' in document.documentElement.dataset ? location.pathname : null;

function current(): Route {
  const rel = location.pathname.startsWith(base) ? location.pathname.slice(base.length) : location.pathname;
  if (location.pathname === nowhere) return { name: 'missing', path: rel };
  // an address of the viewer there was before the app, `files/#root/path`, with a line at its end
  if (/^\/files\/?$/.test(rel) && location.hash.length > 1) {
    const to = `files/${location.hash.slice(1).replace(/:L\d+(-\d+)?$/, '')}`;
    history.replaceState(null, '', `${base}/${to}`);
    return parse(to);
  }
  return parse(rel, location.search);
}

const Ctx = createContext<Route>({ name: 'home' });
const listeners = new Set<() => void>();

/** Go to `to`, a path relative to the base (`p/EXP-…`, `changes?wt=…`). */
export function navigate(to: string, replace = false) {
  const url = `${base}/${to.replace(/^\/+/, '')}`;
  if (replace) history.replaceState(null, '', url);
  else history.pushState(null, '', url);
  window.scrollTo?.(0, 0);
  listeners.forEach((l) => l());
}

export function RouterProvider({ children }: { children: ReactNode }) {
  const [route, setRoute] = useState<Route>(current);
  useEffect(() => {
    const update = () => setRoute(current());
    listeners.add(update);
    window.addEventListener('popstate', update);
    return () => {
      listeners.delete(update);
      window.removeEventListener('popstate', update);
    };
  }, []);
  return <Ctx.Provider value={route}>{children}</Ctx.Provider>;
}

export const useRoute = () => useContext(Ctx);

/** A link within the app: a plain click navigates without a reload; others open as usual. */
export function Link({ to, onNavigate, ...props }: { to: string; onNavigate?: () => void } & AnchorHTMLAttributes<HTMLAnchorElement>) {
  const click = (e: MouseEvent<HTMLAnchorElement>) => {
    props.onClick?.(e);
    if (e.defaultPrevented || e.button !== 0 || e.metaKey || e.ctrlKey || e.shiftKey || e.altKey) return;
    e.preventDefault();
    navigate(to);
    onNavigate?.();
  };
  return <a {...props} href={`${base}/${to}`} onClick={click} />;
}

/** Lines of a file, from and to, both in it. */
export type Lines = [number, number];
/** The lines an address names at its end, `#L12` or `#L12-20`. */
export function linesOf(address: string): Lines | undefined {
  const m = /#L(\d+)(?:-(\d+))?$/.exec(address);
  return m ? [Number(m[1]), Number(m[2] ?? m[1])] : undefined;
}

/** Where in the app a link goes, relative to the base; null for one that leaves it. */
export function placeOf(a: HTMLAnchorElement): string | null {
  const at = new URL(a.href, document.baseURI);
  if (at.origin !== location.origin || !at.pathname.startsWith(`${base}/`)) return null;
  return routeOfHref(at.pathname.slice(base.length + 1) + at.hash);
}

/** The route a link in HTML the server rendered goes to (`p/EXP-…`, `files/notes/a.md`), relative to
 * the base as every link of the app is; null for one that leaves the app. */
export const routeOfHref = (href: string): string | null => (/^(p|c|files|reviews|learn)\/./.test(href) ? href : null);
