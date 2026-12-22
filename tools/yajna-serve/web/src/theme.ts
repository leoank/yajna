// How the app looks to this viewer: light, dark or the system's, and comfortable or compact
// on a desktop. Kept in this browser only. `index.html` applies the saved choice before the
// first paint; this keeps `<html data-theme data-density>` current after that.

import { useEffect, useState } from 'react';

export type Theme = 'system' | 'light' | 'dark';
export type Density = 'comfortable' | 'compact';

const KEY = { theme: 'yajna.theme', density: 'yajna.density' };
const system = matchMedia('(prefers-color-scheme: dark)');

/** What this browser was told to remember, and remembering it: conveniences only, which a private
 * window or blocked storage may forget. */
export function kept(key: string): string | null {
  try {
    return localStorage.getItem(key);
  } catch {
    return null;
  }
}
export function keep(key: string, v: string) {
  try {
    localStorage.setItem(key, v);
  } catch {
    // forgotten when the page is closed
  }
}

function load<T extends string>(key: string, ok: readonly T[], fallback: T): T {
  const v = kept(key);
  return ok.includes(v as T) ? (v as T) : fallback;
}

let theme: Theme = load(KEY.theme, ['system', 'light', 'dark'] as const, 'system');
let density: Density = load(KEY.density, ['comfortable', 'compact'] as const, 'comfortable');
const listeners = new Set<() => void>();

/** Whether the app is drawn dark now. */
export const isDark = () => theme === 'dark' || (theme === 'system' && system.matches);

function apply() {
  document.documentElement.dataset.theme = isDark() ? 'dark' : 'light';
  document.documentElement.dataset.density = density;
  listeners.forEach((f) => f());
}

system.addEventListener('change', () => theme === 'system' && apply());
apply();

export function setTheme(t: Theme) {
  theme = t;
  keep(KEY.theme, t);
  apply();
}

export function setDensity(d: Density) {
  density = d;
  keep(KEY.density, d);
  apply();
}

/** The choices and whether the app is dark, re-rendering when either changes. */
export function useAppearance() {
  const [, tick] = useState(0);
  useEffect(() => {
    const f = () => tick((n) => n + 1);
    listeners.add(f);
    return () => {
      listeners.delete(f);
    };
  }, []);
  return { theme, density, dark: isDark() };
}
