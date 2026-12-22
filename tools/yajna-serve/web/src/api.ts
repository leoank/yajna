// The server's APIs (docs/files-viewer.md 5.2) as typed fetches, read through TanStack
// Query so a slow network shows what was last known while it asks again (ADR-0041).

import { QueryClient, keepPreviousData, useInfiniteQuery, useQuery, type UseQueryOptions } from '@tanstack/react-query';
import { base, notebookBase } from './base';

export class ApiError extends Error {
  constructor(public status: number, message: string) {
    super(message);
  }
}

/** A JSON GET under `root` (the app's base by default). */
export async function getJson<T>(url: string, root = base): Promise<T> {
  let res: Response;
  try {
    // a node's port tells a viewer without the token that it only reads (ADR-0049)
    res = await fetch(`${root}${url}`, token ? { headers: { 'x-yajna-token': token } } : undefined);
  } catch {
    netState.set(false);
    throw new ApiError(0, 'The server could not be reached.');
  }
  netState.set(true);
  const body = await res.json().catch(() => ({ error: res.statusText }));
  if (!res.ok) throw new ApiError(res.status, body.error ?? res.statusText);
  return body as T;
}

/** Whether the server was reachable at the last request, for the one *Reconnecting…* line. */
export const netState = (() => {
  let online = true;
  const subs = new Set<(v: boolean) => void>();
  return {
    get: () => online,
    set(v: boolean) {
      if (v === online) return;
      online = v;
      subs.forEach((s) => s(v));
    },
    subscribe(f: (v: boolean) => void) {
      subs.add(f);
      return () => void subs.delete(f);
    },
  };
})();

export const queryClient = new QueryClient({
  defaultOptions: {
    queries: {
      // what was read stays on screen while it is read again
      staleTime: 15_000,
      gcTime: 30 * 60_000,
      // a server that is not there is asked again, more slowly each time; a refusal is not
      retry: (n, e) => (e instanceof ApiError && e.status >= 400 && e.status < 500 ? false : n < 6),
      retryDelay: (n) => Math.min(800 * 2 ** n, 15_000),
      refetchOnWindowFocus: true,
      placeholderData: (prev: unknown) => prev,
    },
  },
});

// --- the shapes ------------------------------------------------------------------------

export interface Summary {
  id: string;
  type: string;
  title: string;
  status: string | null;
  outcome: string | null;
  /** concluded by an agent, not yet approved by a human (ADR-0042) */
  draft?: boolean;
  kind: string | null;
  project: string | null;
  experiment: string | null;
  created: string | null;
  author: string | null;
  tags: string[];
  note?: string;
}

export interface LogLine {
  date: string;
  time: string;
  author: string;
  html: string;
  path: string;
  line: number;
  /** read from a project's own worktree (ADR-0043): its slug and the worktree */
  scope?: string;
  worktree?: string;
}

/** A project's folder in the files view: its code, its notes, a root inside them. */
export interface Folder {
  label: string;
  path: string;
}

/** A page waiting for a human, and why. */
export type Need = Summary & { why: string };

export interface Overview {
  namespace: string | null;
  shape: string;
  projects: (Summary & {
    experiments: number;
    runs: number;
    phases: { done: number; total: number; active: Summary | null };
    needs: number;
    /** counted in this worktree, the project's own */
    worktree?: string;
  })[];
  collections: { type: string; label: string; count: number; lab_wide?: boolean }[];
  recent: LogLine[];
  tasks_open: number;
  /** in a project's scope (ADR-0043) */
  scope?: { id: string; slug: string | null; title: string; folders: Folder[] };
  needs?: Need[];
}

/** A lab's project as a scope (ADR-0043). */
export interface ProjectScope {
  id: string;
  slug: string;
  title: string;
  status: string | null;
  folders: Folder[];
  /** relative to the notebook's address */
  url: string;
  home: string | null;
  worktrees: (Worktree & { home: boolean; ahead?: number })[];
}

/** A window of a list (ADR-0053): `next` asks for the following one; null on the last. */
export interface ListWindow<T> {
  items: T[];
  next: string | null;
  /** how many in all, where it is cheap to say */
  total?: number;
}

export interface Page extends Summary {
  path: string;
  /** The page's directory in the files view, when it lies under a root. */
  dir?: string | null;
  html: string;
  fields: { key: string; value: string; ids: string[]; file: string | null }[];
  /** What `yajna validate` says is wrong with the page; an invalid page is shown, not hidden. */
  problems?: string[];
  phases?: (Summary & { items: { done: number; total: number } })[];
  experiments?: Summary[];
  experiments_total?: number;
  phases_total?: number;
  runs_total?: number;
  backlinks_total?: number;
  log_total?: number;
  tree?: string;
  items?: { done: number; total: number };
  runs?: { columns: string[]; rows: (Summary & { finished: string | null; metrics: Record<string, string> })[] };
  backlinks: (Summary & { context: string })[];
  log: LogLine[];
}

/** What `/api/search` answers: the best pages with the passage where the words are, and
 * the newest log lines with them. */
export interface SearchResult {
  pages: (Summary & { snippet: string | null })[];
  pages_total: number;
  /** false when there are at least `pages_total` (the count stops at a cap) */
  pages_exact: boolean;
  log: LogLine[];
  log_total: number;
  log_exact: boolean;
  /** in a project's scope: how many more are outside it */
  outside?: { pages: number; log: number };
}

export interface Task {
  done: boolean;
  page: Summary | null;
  path: string;
  line: number;
  section: string | null;
  html: string;
}

export interface Info {
  notebook: string;
  version: string;
  review: boolean;
  local?: boolean;
  /** log lines, todos and new pages can be written here (ADR-0045) */
  write?: boolean;
  /** served by a node at its root (ADR-0049): the home page across every notebook */
  node?: boolean;
  /** served by the hub at its root (ADR-0050): every node this client may reach */
  hub?: boolean;
  client?: string | null;
  /** why the server refused a write from here; its write controls are gone (`postJson`) */
  refused?: string;
}

export interface Worktree {
  name: string;
  branch: string | null;
  path: string;
  head: string | null;
  current: boolean;
  url: string;
  changed?: number;
  staged?: number;
  untracked?: number;
  conflicted?: number;
}

export interface ReviewSummary {
  id: string;
  title: string;
  status: string;
  kind: string;
  ref: string;
  open: number;
  threads: number;
  elsewhere: string | null;
}

/** A review waiting for the human (ADR-0046), as `yajna review inbox --json` gives it. */
export interface InboxReview {
  id: string;
  title: string;
  status: string;
  /** merge: a branch waiting to be merged; sign: approving signs pages; read: nothing waits */
  group: 'merge' | 'sign' | 'read';
  kind: string;
  ref: string;
  base: string;
  head: string;
  created: string;
  author: string;
  project: string | null;
  about: string[];
  signs: string[];
  threads: { open: number; addressed: number; outdated: number; resolved: number; all: number };
  pre_review: { when: string; by: string; at: string; said: string; current: boolean } | null;
  approvable: boolean;
  in: string | null;
  version: string;
}
export interface Inbox {
  reviews: InboxReview[];
  /** pages with `review: pending` no open review covers; `needed` when [review] sign asks */
  pages: { id: string; type: string; title: string; needed: boolean }[];
  /** decision records an agent proposed, waiting to be accepted (`yajna adr accept`) */
  decisions?: { path: string; number: string; title: string; project: string | null; date: string | null }[];
}

// --- the queries -----------------------------------------------------------------------

type Opts<T> = Omit<UseQueryOptions<T, Error>, 'queryKey' | 'queryFn'>;
const q = encodeURIComponent;

export const keys = {
  info: ['info'] as const,
  overview: ['overview'] as const,
  page: (id: string) => ['page', id] as const,
  list: (type?: string, project?: string) => ['list', type ?? '', project ?? ''] as const,
  log: ['log'] as const,
  tasks: (done: boolean) => ['tasks', done] as const,
  reviews: ['reviews'] as const,
  inbox: ['inbox'] as const,
  worktrees: ['worktrees'] as const,
  projects: ['projects'] as const,
  search: (text: string, limit: number) => ['search', text, limit] as const,
};

export const fetchers = {
  info: () => getJson<Info>('/api/info'),
  overview: () => getJson<Overview>('/api/notebook'),
  page: (id: string) => getJson<Page>(`/api/pages/${q(id)}`),
  list: (type?: string, project?: string, cursor?: string) =>
    getJson<ListWindow<Summary>>(`/api/pages?${type ? `type=${q(type)}` : ''}${project ? `&project=${q(project)}` : ''}${cursor ? `&cursor=${q(cursor)}` : ''}`),
  log: (cursor?: string) => getJson<ListWindow<LogLine>>(`/api/log?limit=100${cursor ? `&cursor=${q(cursor)}` : ''}`),
  tasks: (done: boolean, cursor?: string) => getJson<ListWindow<Task>>(`/api/tasks?done=${done}${cursor ? `&cursor=${q(cursor)}` : ''}`),
  reviews: (cursor?: string) => getJson<ListWindow<ReviewSummary>>(`/api/reviews${cursor ? `?cursor=${q(cursor)}` : ''}`),
  inbox: () => getJson<Inbox>('/api/inbox'),
  // pages and log lines are two lists (ADR-0053), read together for the search screen
  search: async (text: string, limit: number): Promise<SearchResult> => {
    type Hits<T> = ListWindow<T> & { exact: boolean; outside?: number };
    const [pages, log] = await Promise.all([
      getJson<Hits<Summary & { snippet: string | null }>>(`/api/search?q=${q(text)}&limit=${limit}`),
      getJson<Hits<LogLine>>(`/api/search?in=log&q=${q(text)}&limit=20`),
    ]);
    return {
      pages: pages.items,
      pages_total: pages.total ?? pages.items.length,
      pages_exact: pages.exact,
      log: log.items,
      log_total: log.total ?? log.items.length,
      log_exact: log.exact,
      outside: pages.outside !== undefined ? { pages: pages.outside, log: 0 } : undefined,
    };
  },
  // a lab's projects with their worktrees; none where the server has no scopes
  projects: async () => {
    try {
      return await getJson<{ projects: ProjectScope[]; others: (Worktree & { ahead?: number })[] }>('/api/projects', notebookBase);
    } catch (e) {
      if (e instanceof ApiError && e.status === 404) return { projects: [] as ProjectScope[], others: [] };
      throw e;
    }
  },
  // the notebook's own list, whichever worktree this app shows
  worktrees: async () => {
    try {
      return (await getJson<{ worktrees: Worktree[] }>('/api/worktrees', notebookBase)).worktrees;
    } catch (e) {
      if (e instanceof ApiError && e.status === 404) return [] as Worktree[];
      throw e;
    }
  },
};

export const useInfo = () => useQuery({ queryKey: keys.info, queryFn: fetchers.info, staleTime: Infinity });
export const useOverview = () => useQuery({ queryKey: keys.overview, queryFn: fetchers.overview });
export const usePage = (id: string) => useQuery({ queryKey: keys.page(id), queryFn: () => fetchers.page(id) });
/** A list read window by window (ADR-0053): `fetchNextPage` reads the next. */
export const useList = (type?: string, project?: string, o: { enabled?: boolean } = {}) =>
  useInfiniteQuery({
    queryKey: keys.list(type, project),
    queryFn: ({ pageParam }) => fetchers.list(type, project, pageParam),
    initialPageParam: undefined as string | undefined,
    getNextPageParam: (last) => last.next ?? undefined,
    ...o,
  });
export const useReviews = () =>
  useInfiniteQuery({
    queryKey: keys.reviews,
    queryFn: ({ pageParam }) => fetchers.reviews(pageParam),
    initialPageParam: undefined as string | undefined,
    getNextPageParam: (last) => last.next ?? undefined,
  });
/** The newest reviews of the worktree served at `root`, for a comment to go to one. */
export const useReviewsIn = (root: string) =>
  useQuery({
    queryKey: [...keys.reviews, root],
    queryFn: async () => (await getJson<ListWindow<ReviewSummary>>('/api/reviews?limit=500', root)).items,
  });
export const useLog = () =>
  useInfiniteQuery({
    queryKey: keys.log,
    queryFn: ({ pageParam }) => fetchers.log(pageParam),
    initialPageParam: undefined as string | undefined,
    getNextPageParam: (last) => last.next ?? undefined,
  });
export const useTasks = (done: boolean) =>
  useInfiniteQuery({
    queryKey: keys.tasks(done),
    queryFn: ({ pageParam }) => fetchers.tasks(done, pageParam),
    initialPageParam: undefined as string | undefined,
    getNextPageParam: (last) => last.next ?? undefined,
  });
/** Search as it is typed: nothing for fewer than two characters, the last answer kept
 * while the next one comes. */
export const useSearch = (text: string, limit = 50) =>
  useQuery({
    queryKey: keys.search(text.trim(), limit),
    queryFn: () => fetchers.search(text.trim(), limit),
    enabled: text.trim().length >= 2,
    placeholderData: keepPreviousData,
    staleTime: 10_000,
  });
export const useProjects = () => useQuery({ queryKey: keys.projects, queryFn: fetchers.projects, refetchInterval: 15_000 });
export const useWorktrees = () => useQuery({ queryKey: keys.worktrees, queryFn: fetchers.worktrees, refetchInterval: 10_000 });

/** Read a page before it is opened: on hover or focus of a link to it. */
export const prefetchPage = (id: string) => void queryClient.prefetchQuery({ queryKey: keys.page(id), queryFn: () => fetchers.page(id) });

// --- writes (ADR-0040) -------------------------------------------------------------------

/** `yajna serve --review`'s token from the URL, kept out of the address bar and, so that a
 * reload can still write, in this tab's storage until the tab is closed. Kept by the app's
 * base: a node and a `serve` on one address are different servers. */
let token = '';
const TOKEN = `yajna-token:${notebookBase}`;
export function takeToken() {
  const t = new URLSearchParams(location.search).get('token');
  try {
    if (t) sessionStorage.setItem(TOKEN, t);
    else token = sessionStorage.getItem(TOKEN) ?? '';
  } catch {
    // no storage here (a private window): the token lasts until a reload
  }
  if (t) {
    token = t;
    const s = new URLSearchParams(location.search);
    s.delete('token');
    history.replaceState(null, '', location.pathname + (s.size ? `?${s}` : '') + location.hash);
  }
}

export async function postJson<T>(url: string, body: unknown, root = base): Promise<T> {
  const res = await fetch(`${root}${url}`, {
    method: 'POST',
    headers: { 'content-type': 'application/json', 'x-yajna-token': token },
    body: JSON.stringify(body),
  });
  const out = await res.json().catch(() => ({ error: res.statusText }));
  if (res.status === 403) refuse(out.error ?? res.statusText);
  if (!res.ok) throw new ApiError(res.status, out.error ?? res.statusText);
  return out as T;
}

/** The server does not take writes from this page: its write controls go, and the shell
 * says why. A token it does not know is forgotten. */
function refuse(why: string) {
  try {
    sessionStorage.removeItem(TOKEN);
  } catch {
    // nothing was kept
  }
  queryClient.setQueryData<Info>(keys.info, (i) => i && { ...i, review: false, write: false, refused: why });
}

/** A name for one write, kept across its retries so the server applies it once (ADR-0045). */
export function writeId(): string {
  try {
    return crypto.randomUUID();
  } catch {
    // not a secure context: random enough for one person's writes
    return `w-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 12)}`;
  }
}
