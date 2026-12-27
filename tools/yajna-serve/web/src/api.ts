// The server's APIs (docs/files-viewer.md 5.2) as typed fetches, read through TanStack
// Query so a slow network shows what was last known while it asks again (ADR-0041).

import { QueryClient, keepPreviousData, useInfiniteQuery, useQuery } from '@tanstack/react-query';
import { base, notebookBase, nodeBase } from './base';

export class ApiError extends Error {
  constructor(public status: number, message: string) {
    super(message);
  }
}

/** One request under `root` (the app's base by default), and its JSON. A network that fails says so
 * in words, and to the one *Reconnecting…* line. */
async function request<T>(url: string, root: string, init: RequestInit = {}): Promise<T> {
  return (await answered<T>(url, root, init)).body;
}

/** `request`, with what the server calls the answer; the body is null when it is what `init` says is held. */
async function answered<T>(url: string, root: string, init: RequestInit): Promise<{ body: T; etag?: string }> {
  let res: Response;
  try {
    // with the token, a server that lets its bearer write knows this page may
    res = await fetch(`${root}${url}`, { ...init, headers: { ...init.headers, ...(token ? { 'x-yajna-token': token } : {}) } });
  } catch {
    netState.set(false);
    throw new ApiError(0, 'the server could not be reached');
  }
  netState.set(true);
  if (res.status === 304) return { body: null as T };
  const body = await res.json().catch(() => ({ error: `the server answered ${res.status}` }));
  if (!res.ok) throw new ApiError(res.status, body.error ?? `the server answered ${res.status}`);
  return { body, etag: res.headers.get('etag') ?? undefined };
}

const getJson = <T,>(url: string, root = base) => request<T>(url, root);

/** `url`'s JSON, or what is kept under `key` when the server says that it is still that. */
async function getChanged<T extends { etag?: string }>(url: string, key: readonly unknown[]): Promise<T> {
  const kept = queryClient.getQueryData<T>(key);
  const { body, etag } = await answered<T | null>(url, base, kept?.etag ? { headers: { 'if-none-match': kept.etag } } : {});
  return body ? { ...body, etag } : kept!;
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
  /** what it asks and what came of it, in one line each (ADR-0056) */
  asks?: string | null;
  found?: string | null;
  /** the line it is listed by where it has neither */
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

/** A commit, wherever one is told of; `time` in seconds since the epoch. */
export interface Commit {
  sha: string;
  short: string;
  time: number;
  subject: string;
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

/** What answers here: a notebook, a node's root (ADR-0049) or a hub's (ADR-0050). */
export interface Info {
  serves: 'notebook' | 'node' | 'hub';
  /** the notebook's; null on a node or a hub */
  namespace: string | null;
  version: string;
  local: boolean;
  /** reviews can be written here */
  review: boolean;
  /** log lines, todos and new pages can be written here (ADR-0045) */
  write: boolean;
  /** the client whose token this browser holds, at a hub */
  client: string | null;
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
  /** whether its author has said what it is */
  overview: boolean;
  approvable: boolean;
  in: string | null;
  version: string;
}
export interface Inbox {
  reviews: InboxReview[];
  /** pages with `review: pending` no open review covers; `needed` when [review] sign asks */
  pages: { id: string; type: string; title: string; needed: boolean }[];
  /** decision records an agent proposed, waiting to be accepted (`yajna adr accept`); `file` is where the files view has it */
  decisions?: { path: string; file?: string | null; number: string; title: string; project: string | null; date: string | null }[];
}

// --- changes (ADR-0038) -------------------------------------------------------------------

export interface Change {
  rel: string;
  /** in the files view, where a root shows it */
  path: string | null;
  status: string;
  old?: string;
}
export interface GitStatus {
  branch: string | null;
  head: string | null;
  upstream: string | null;
  ahead: number;
  behind: number;
  unstaged: Change[];
  staged: Change[];
  untracked: Change[];
  conflicted: Change[];
  tree: string | null;
}
export interface LoggedCommit extends Commit {
  author: string;
  parents: string[];
  files: Change[];
}
export interface Diff {
  diff: string;
  binary: boolean;
  truncated: boolean;
  hunks: { header: string; id: string }[];
}

// --- one review (docs/review.md 7.2) -------------------------------------------------------

export interface Anchor {
  raw: string;
  path?: string;
  from?: number;
  to?: number;
  heading?: string;
  commit?: string;
}
export interface Reply {
  when: string;
  author: string;
  action: 'addressed' | 'resolved' | 'reopened' | null;
  commit: string | null;
  text: string;
}
export interface Thread {
  n: number;
  state: 'open' | 'addressed' | 'resolved' | 'outdated';
  anchor: Anchor;
  quote: string[];
  replies: Reply[];
}
export interface ChangedFile {
  status: string;
  path: string;
  old?: string;
  /** a phase's review by its commits (ADR-0047): the file between its own commits */
  from?: string;
  to?: string;
  /** when the file is shown at one commit, because other work changed it in between */
  commit?: Commit | null;
}
export interface Fix extends Commit {
  parent: string;
  threads: number[];
  files: ChangedFile[];
}
export interface Review {
  /** what the server calls this answer, to ask whether there is another */
  etag?: string;
  id: string;
  title: string;
  status: string;
  kind: string;
  ref: string;
  base: string;
  head: string;
  about: string[];
  author: string;
  summary: string;
  files: ChangedFile[];
  /** the phase's commits it reads, for a review of a phase by its commits */
  commits: Commit[] | null;
  rounds: string[];
  since: { from: string; files: ChangedFile[] } | null;
  fixes: Fix[];
  unreviewed: ChangedFile[];
  threads: Thread[];
  problems: string[];
  version: string;
}
/** Which file of a review is shown, and between which commits: the review's base and head, a
 * round's or a fix's two commits, or the head and the working tree (`work`). */
export interface Sides {
  path: string;
  old?: string;
  work?: boolean;
  from?: string;
  to?: string;
}

// --- files (ADR-0028) ----------------------------------------------------------------------

export interface Root {
  name: string;
  path: string;
  exists: boolean;
}
export interface FileEntry {
  name: string;
  kind: string;
  size?: number;
  mtime?: number;
}
export interface FileStat {
  path: string;
  kind: string;
  size?: number;
  mtime?: number;
  mime: string;
  text: boolean;
}

// --- a node's home (ADR-0049) and a hub's (ADR-0050) ---------------------------------------

export interface NodeHomeData {
  notebooks: { namespace: string; shape: string; url: string }[];
  projects: {
    namespace: string;
    id: string;
    title: string | null;
    status: string;
    url: string;
    phase: { id: string; title: string; done: number; total: number; url: string } | null;
  }[];
  recent: {
    log: { namespace: string; date: string; time: string; author: string; text: string }[];
    commits: (Commit & { namespace: string; author: string })[];
  };
  agents: {
    sessions: { namespace: string; id: string; title: string; author: string; started: string; url: string }[];
    worktrees: { namespace: string; branch: string; path: string; changed: number }[];
  };
}
export interface NodeWaiting {
  waiting: { namespace: string; merge: number; sign: number; read: number; pages: number; decisions: number; url: string }[];
}
export interface HubNodes {
  nodes: string[];
  client: string;
  grants: { node: string; notebook: string; access: string }[];
}

// --- lessons (ADR-0062) ---------------------------------------------------------------------

export type Stage = 'waiting' | 'probing' | 'planning' | 'teaching' | 'tangent' | 'done' | 'abandoned';
/** Whether somebody teaches a lesson now, and, when nothing here wakes them, what to type in a session. */
export interface Teacher {
  state: 'none' | 'starting' | 'writing' | 'waiting' | 'asks' | 'away' | 'stopped';
  by: string | null;
  line: string | null;
  /** the server starts and wakes teachers itself */
  starts: boolean;
  /** what went wrong, when something did */
  why: string | null;
  /** what the teacher asks its owner to allow: a tool, and what it would do as JSON */
  held: { id: string; tool: string; input: string }[];
}
export interface LessonSummary {
  id: string;
  title: string;
  asks: string;
  found: string | null;
  kind: string;
  stage: Stage;
  /** a question is open */
  waits: boolean;
  /** it has been for three days */
  stale: boolean;
  n: number;
  active: string | null;
  project: string | null;
  /** for a tangent: its lesson, and the block it went off from */
  parent: string | null;
  on: number | null;
  created: string;
  /** null when the lesson is over */
  teacher: Teacher | null;
}
/** One thing said in a lesson. What it holds goes by its kind (`schema/learn/`); `html` has its markdown
 * rendered. What would give an answer away is not in it until it does not. */
export interface Block {
  n: number;
  at: string;
  by: string;
  kind: string;
  node?: string;
  role?: 'probe' | 'predict' | 'check';
  text?: string;
  options?: string[];
  /** a quiz's right option, from 1; a recall's answer is in `html` */
  answer?: number | string;
  to?: number;
  on?: number;
  quote?: string;
  pick?: number;
  correct?: boolean;
  confidence?: number;
  thinking?: string;
  reading?: string;
  dont_know?: boolean;
  agree?: boolean;
  path?: string;
  lines?: string;
  /** where the files view has a walk's file, and whether it no longer has those lines */
  file?: string | null;
  changed?: boolean;
  id?: string;
  also?: string;
  /** a tangent that was put on the plan */
  tangent?: string;
  html: { [field: string]: string | string[] | undefined };
}
/** A tangent as its lesson has it; `label` is what the plan calls it, when it was put there. */
export interface Tangent extends LessonSummary {
  label: string | null;
}
export interface Lesson extends LessonSummary {
  tangents: Tangent[];
  learner: string;
  /** the goal as HTML: the learner's words, then the teacher's */
  goal: string;
  about: string[];
  sources: { path: string; file: string | null }[];
  /** the number of the block that waits for an answer */
  open: number | null;
  plan: { n: number; approach: string; map: string; nodes: string[]; on: string | null; been: string[] } | null;
  blocks: Block[];
  version: string;
}

// --- the queries -----------------------------------------------------------------------
// Every read of the server is one of these, under the key it is kept and forgotten by.

const q = encodeURIComponent;

/** A query string of what is given: `?a=1&b=2`, empty without any. */
function args(given: Record<string, string | number | boolean | undefined | null>): string {
  const pairs = Object.entries(given).filter(([, v]) => v !== undefined && v !== null && v !== '');
  return pairs.length ? `?${pairs.map(([k, v]) => `${k}=${q(String(v))}`).join('&')}` : '';
}

export const keys = {
  info: ['info'] as const,
  overview: ['overview'] as const,
  page: (id: string) => ['page', id] as const,
  list: (type?: string) => ['list', type ?? ''] as const,
  log: ['log'] as const,
  tasks: ['tasks'] as const,
  reviews: ['reviews'] as const,
  review: (id: string) => ['review', id] as const,
  inbox: ['inbox'] as const,
  lessons: ['lessons'] as const,
  lesson: (id: string) => ['lesson', id] as const,
  worktrees: ['worktrees'] as const,
  projects: ['projects'] as const,
  /** by the address of the worktree asked, as the three below */
  status: (at: string) => ['git-status', at] as const,
  commits: (at: string) => ['git-log', at] as const,
  diff: (at: string, d: DiffOf) => ['git-diff', at, d.path, d.old ?? '', d.from, d.to] as const,
  stat: (path: string) => ['file', path] as const,
  dir: (path: string) => ['dir', path] as const,
  rendered: (path: string) => ['rendered', path] as const,
};

/** How often what may change under the reader is asked again, in milliseconds. */
const OFTEN = 4_000;
const NOW_AND_THEN = 15_000;
const SELDOM = 60_000;

const nothingWithout404 = <T,>(none: T) => (e: unknown): T => {
  if (e instanceof ApiError && e.status === 404) return none;
  throw e;
};

export const useInfo = () => useQuery({ queryKey: keys.info, queryFn: () => getJson<Info>('/api/info'), staleTime: Infinity });
/** Whether the notebook is on a node, whose home page has every notebook of the machine. A server on a socket has
 * the same addresses and no home. */
export const useOnNode = () => useQuery({ queryKey: ['on-node'], queryFn: () => getJson<Info>('/api/info', nodeBase!).then((i) => i.serves === 'node').catch(nothingWithout404(false)), enabled: nodeBase !== null, staleTime: Infinity }).data ?? false;
export const useOverview = () => useQuery({ queryKey: keys.overview, queryFn: () => getJson<Overview>('/api/notebook') });
const page = (id: string) => ({ queryKey: keys.page(id), queryFn: () => getJson<Page>(`/api/pages/${q(id)}`) });
export const usePage = (id: string) => useQuery(page(id));

/** A list, window by window (ADR-0053): what has been read of it, how many there are in all, and
 * `more` to read the next. The one way every list here is paged. Asking it again asks for every
 * window read so far, one after another, so no list is asked on a clock. */
export function useWindows<T, W extends ListWindow<T> = ListWindow<T>>(key: readonly unknown[], url: string, o: { given?: Record<string, string | number | boolean | undefined>; root?: string; enabled?: boolean } = {}) {
  const list = useInfiniteQuery({
    queryKey: [...key, o.given ?? {}],
    queryFn: ({ pageParam }) => getJson<W>(`${url}${args({ ...o.given, cursor: pageParam })}`, o.root),
    initialPageParam: undefined as string | undefined,
    getNextPageParam: (last) => last.next ?? undefined,
    enabled: o.enabled,
  });
  const items = list.data?.pages.flatMap((w) => w.items);
  return {
    items,
    total: list.data?.pages[0]?.total ?? items?.length ?? 0,
    error: list.error,
    refetch: () => void list.refetch(),
    hasMore: list.hasNextPage,
    loadingMore: list.isFetchingNextPage,
    more: () => void list.fetchNextPage(),
  };
}
export type Windows<T> = ReturnType<typeof useWindows<T>>;

export const useList = (type: string, enabled = true) => useWindows<Summary>(keys.list(type), '/api/pages', { given: { type }, enabled });
export const useLog = () => useWindows<LogLine>(keys.log, '/api/log');
export const useTasks = (done: boolean) => useWindows<Task>(keys.tasks, '/api/tasks', { given: { done } });
/** The notebook's reviews, or a project's (its ID). */
export const useReviews = (project?: string, enabled = true) => useWindows<ReviewSummary>(keys.reviews, '/api/reviews', { given: { project }, enabled });
/** The newest reviews of the worktree served at `root`, for a comment to go to one. */
export const useReviewsIn = (root: string) => useWindows<ReviewSummary>([...keys.reviews, root], '/api/reviews', { given: { limit: 500 }, root });
export const useInbox = () => useQuery({ queryKey: keys.inbox, queryFn: () => getJson<Inbox>('/api/inbox'), refetchInterval: NOW_AND_THEN, retry: false });
export const useReview = (id: string) => useQuery({ queryKey: keys.review(id), queryFn: () => getChanged<Review>(`/api/reviews/${q(id)}`, keys.review(id)), refetchInterval: OFTEN });
/** A review as it is now, read once: a write to it carries its version. */
export const readReview = (id: string, at: string) => getJson<Review>(`/api/reviews/${q(id)}`, at);
export const useReviewFile = (id: string, s: Sides) =>
  useQuery({
    queryKey: [...keys.review(id), 'file', s.path, s.old, s.work, s.from, s.to],
    queryFn: () => getJson<{ base: string | null; head: string | null }>(`/api/reviews/${q(id)}/file${args({ path: s.path, old: s.old, work: s.work || undefined, from: s.from && s.to && s.from, to: s.from && s.to && s.to })}`),
    refetchInterval: s.work ? OFTEN : false,
  });

export const useLessons = () => useWindows<LessonSummary>(keys.lessons, '/api/lessons');

/** The last block before one that is missing. The learner's own may come back before the one a teacher
 * posted a moment earlier, which has still to be asked for. */
export function readUpTo(l: Lesson | undefined): number {
  let n = 0;
  for (const b of l?.blocks ?? []) {
    if (b.n !== n + 1) break;
    n = b.n;
  }
  return n;
}
/** `now`, what the server gave of a lesson after a block, put to what was there before. */
export function withBlocks(before: Lesson | undefined, now: Lesson): Lesson {
  const blocks = new Map((before?.id === now.id ? before.blocks : []).map((b) => [b.n, b]));
  for (const b of now.blocks) blocks.set(b.n, b);
  return { ...now, blocks: [...blocks.values()].sort((a, b) => a.n - b.n) };
}
/** A lesson: after the first time, only what was said since the last block it has. */
export const useLesson = (id: string) =>
  useQuery({
    queryKey: keys.lesson(id),
    queryFn: async () => {
      const before = queryClient.getQueryData<Lesson>(keys.lesson(id));
      return withBlocks(before, await getJson<Lesson>(`/api/lessons/${q(id)}${args({ after: readUpTo(before) || undefined })}`));
    },
    // the stream says when there is more
    staleTime: Infinity,
  });
/** What the learner does in a lesson; its blocks come back as they are after it. */
export async function sendToLesson(id: string, action: string, body: Record<string, unknown>, write = writeId()): Promise<Lesson & { made?: string }> {
  const now = await postJson<Lesson & { made?: string }>(`/api/lessons/${q(id)}/${action}`, { id: write, ...body });
  queryClient.setQueryData<Lesson>(keys.lesson(id), (before) => withBlocks(before, now));
  const has = queryClient.getQueryData<Lesson>(keys.lesson(id));
  if (readUpTo(has) < (has?.blocks.at(-1)?.n ?? 0)) void queryClient.invalidateQueries({ queryKey: keys.lesson(id) });
  void queryClient.invalidateQueries({ queryKey: keys.lessons });
  return now;
}

/** Search as it is typed: nothing for fewer than two characters, the last answer kept while the
 * next one comes. Pages and log lines are two lists (ADR-0053), read together. */
export function useSearch(text: string, limit = 50) {
  type Hits<T> = ListWindow<T> & { exact: boolean; outside?: number };
  const asked = text.trim();
  return useQuery({
    queryKey: ['search', asked, limit],
    queryFn: async (): Promise<SearchResult> => {
      const [pages, log] = await Promise.all([
        getJson<Hits<Summary & { snippet: string | null }>>(`/api/search${args({ q: asked, limit })}`),
        getJson<Hits<LogLine>>(`/api/search${args({ in: 'log', q: asked, limit: 20 })}`),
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
    enabled: asked.length >= 2,
    placeholderData: keepPreviousData,
    staleTime: 10_000,
  });
}

/** A lab's projects with their worktrees; none where the server has no scopes. */
export const useProjects = () =>
  useQuery({
    queryKey: keys.projects,
    queryFn: () => getJson<{ projects: ProjectScope[]; others: (Worktree & { ahead?: number })[] }>('/api/projects', notebookBase).catch(nothingWithout404({ projects: [], others: [] })),
    refetchInterval: NOW_AND_THEN,
  });
/** The notebook's own list, whichever worktree this app shows. */
export const useWorktrees = () =>
  useQuery({
    queryKey: keys.worktrees,
    queryFn: () => getJson<{ worktrees: Worktree[] }>('/api/worktrees', notebookBase).then((w) => w.worktrees).catch(nothingWithout404<Worktree[]>([])),
    refetchInterval: NOW_AND_THEN,
  });

/** The roots of the notebook served at `at` (the app's own by default). */
export const useRoots = (at = base) => useQuery({ queryKey: ['roots', at], queryFn: () => getJson<Root[]>('/api/files/roots', at), staleTime: Infinity });
/** What git says of the worktree served at `at`; it needs a path under one of its roots. */
export function useGitStatus(at: string) {
  const root = useRoots(at).data?.find((r) => r.exists)?.name;
  const status = useQuery({ queryKey: keys.status(at), queryFn: () => getJson<GitStatus>(`/api/git/status${args({ path: root })}`, at), enabled: !!root, refetchInterval: OFTEN });
  return { ...status, root };
}
/** The commits up to `head`, from its first window whenever it moves. */
export const useCommits = (at: string, root?: string, head?: string | null) => useWindows<LoggedCommit>([...keys.commits(at), head], '/api/git/log', { given: { path: root, limit: 20 }, root: at, enabled: !!root && head !== undefined });
export interface DiffOf {
  path: string;
  old?: string;
  from: string;
  to: string;
}
/** A file's diff; one of the working tree is asked again as it is worked on. */
export function useDiff(at: string, d: DiffOf) {
  const live = d.to === 'WORK' || d.to === 'INDEX';
  return useQuery({
    queryKey: keys.diff(at, d),
    queryFn: () => getJson<Diff>(`/api/git/diff${args({ path: d.path, from: d.from, to: d.to, old: d.old })}`, at),
    refetchInterval: live ? OFTEN : false,
    staleTime: live ? 0 : Infinity,
  });
}

export const useStat = (path: string) => useQuery({ queryKey: keys.stat(path), queryFn: () => getJson<FileStat>(`/api/files/stat${args({ path })}`) });
export const useDir = (path: string) => useWindows<FileEntry>(keys.dir(path), '/api/files/list', { given: { path } });
export const useRendered = (path: string) => useQuery({ queryKey: keys.rendered(path), queryFn: () => getJson<{ html: string }>(`/api/files/render${args({ path })}`) });
/** A file's bytes, for an image, a video, a download or the code view. */
export const rawUrl = (path: string) => `${base}/api/files/raw${args({ path })}`;

export const useNodeHome = () => useQuery({ queryKey: ['node-home'], queryFn: () => getJson<NodeHomeData>('/api/home'), refetchInterval: SELDOM });
export const useNodeWaiting = () => useQuery({ queryKey: ['node-waiting'], queryFn: () => getJson<NodeWaiting>('/api/home/waiting'), refetchInterval: SELDOM });
export const useHubNodes = () => useQuery({ queryKey: ['hub-nodes'], queryFn: () => getJson<HubNodes>('/api/hub/nodes'), refetchInterval: NOW_AND_THEN, retry: false });

/** Read a page before it is opened: on hover or focus of a link to it. */
export const prefetchPage = (id: string) => void queryClient.prefetchQuery(page(id));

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
  try {
    return await request<T>(url, root, { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify(body) });
  } catch (e) {
    if (e instanceof ApiError && e.status === 403) refuse(e.message);
    throw e;
  }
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
