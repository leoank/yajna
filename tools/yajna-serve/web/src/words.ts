// How the app writes a count, a time and a page's line, the same on every screen (docs/style.md).

import type { Summary } from './api';

/** `1 page`, `2 pages`. */
export const plural = (n: number, one: string, many = `${one}s`) => `${n} ${n === 1 ? one : many}`;

const two = (n: number) => String(n).padStart(2, '0');

/** `2026-12-22 14:06`, where the reader is. */
export function fullTime(secs: number): string {
  const d = new Date(secs * 1000);
  return `${d.getFullYear()}-${two(d.getMonth() + 1)}-${two(d.getDate())} ${two(d.getHours())}:${two(d.getMinutes())}`;
}

/** `3 h ago` within a day, the date after that; `fullTime` goes in its title. */
export function when(secs: number): string {
  const s = Math.max(0, Date.now() / 1000 - secs);
  if (s < 60) return 'just now';
  if (s < 3600) return `${Math.floor(s / 60)} min ago`;
  if (s < 86400) return `${Math.floor(s / 3600)} h ago`;
  return fullTime(secs).slice(0, 10);
}

/** A commit's SHA as it is shown: seven characters. */
export const short = (sha: string) => sha.slice(0, 7);

/** The one line a page is listed by: what an experiment or a run asks, the title of the rest; for a
 * run that does not say what it tried, what it found. Never its ID, which is beside it. */
export const line = (p: Summary) => p.asks || (p.title !== p.id ? p.title : p.note || p.found) || 'No line of its own yet';
/** What came of it, or the line its parent gives it, when that says more. */
export const under = (p: Summary) => [p.found, p.asks ? undefined : p.note].find((x) => x && x !== line(p)) ?? undefined;

export const typeLabel = (t: string) => t.replace(/_/g, ' ');

/** A review's title without the ID it opens with, which is shown beside it. */
export const reviewTitle = (r: { id: string; title: string; ref: string }) => (r.title.startsWith(r.ref) ? r.title.slice(r.ref.length).trim() : r.title) || r.ref || r.id;
/** What a review is of: `phase PHS-…`, `range 1a2b3c4..HEAD`. */
export const reviewOf = (r: { kind: string; ref: string }) => `${r.kind} ${r.ref.replace(/[0-9a-f]{40}/g, short)}`;
