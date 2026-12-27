// The frame of every screen: a sidebar with the notebook, its scope (a project, or all of
// them, ADR-0043) or worktree, and its sections; a top bar and a drawer on a phone, a thin
// loading bar and one quiet line while the server cannot be reached.

import { Fragment, useEffect, useRef, useState, type ReactNode } from 'react';
import { useIsFetching } from '@tanstack/react-query';
import { ArrowLeft, BookOpen, Boxes, ChevronsUpDown, FileText, FlaskConical, FolderTree, GitBranch, GitPullRequestArrow, GraduationCap, House, Info, ListChecks, Menu as MenuIcon, Monitor, Moon, Rows2, Rows3, ScrollText, Layers, Search, Sun } from 'lucide-react';
import { ApiError, netState, useInfo, useOnNode, useOverview, useProjects, useWorktrees, type Overview, type ProjectScope, type Worktree } from './api';
import { at, base, nodeBase, notebookBase, scope, shownWorktree } from './base';
import { Beside } from './learn/beside';
import { useBeside } from './panel';
import { Menu, MenuItem, Segmented } from './parts';
import { Hover } from './peek';
import { Link, useRoute } from './router';
import { SearchBox } from './search';
import { keep, kept, setDensity, setTheme, useAppearance, type Density, type Theme } from './theme';
import { plural } from './words';

function useOnline() {
  const [on, setOn] = useState(netState.get());
  useEffect(() => netState.subscribe(setOn), []);
  return on;
}

/** The thin bar at the top, shown only when a request takes long enough to notice. */
function Loading() {
  const busy = useIsFetching() > 0;
  const [shown, setShown] = useState(false);
  useEffect(() => {
    if (!busy) return setShown(false);
    const t = setTimeout(() => setShown(true), 300);
    return () => clearTimeout(t);
  }, [busy]);
  return shown ? <div className="progress-bar" /> : null;
}

export const dirty = (w: Worktree) => (w.changed ?? 0) + (w.staged ?? 0) + (w.untracked ?? 0) + (w.conflicted ?? 0);

/** The same screen at another address: a worktree's or a project's, `url` relative to the
 * notebook ('' for the served checkout). A changes view's worktree is not carried over. */
function sameScreen(url: string) {
  const path = location.pathname.slice(base.length);
  const rel = path.startsWith('/changes') ? '/changes' : path + location.search;
  return `${notebookBase}/${url.replace(/\/$/, '')}${rel || '/'}`.replace(/^\/\//, '/');
}

/** Where a worktree's app is, the same screen within it. */
function worktreeUrl(w: Worktree) {
  return sameScreen(w.current ? '' : w.url);
}

function wtNote(w: Worktree & { ahead?: number }) {
  const bits = [];
  if (w.ahead) bits.push(`${plural(w.ahead, 'commit')} ahead`);
  if (dirty(w)) bits.push(`${dirty(w)} uncommitted`);
  return bits.join(' · ');
}

/** The scope switcher of a lab (ADR-0043): *All projects*, or one project shown from its own
 * worktree, each project's other worktrees under it, and the worktrees of no project. */
function ScopeSwitch({ projects, others }: { projects: ProjectScope[]; others: (Worktree & { ahead?: number })[] }) {
  const { data: wts } = useWorktrees();
  const mine = scope ? projects.find((p) => p.slug === scope!.slug) : undefined;
  const current = wts?.find((w) => w.current);
  const shown = useShown();
  const label = mine ? mine.title : shownWorktree && !scope ? shownWorktree : 'All projects';
  return (
    <Menu
      label="What this shows: one project, or all of them"
      className="scope"
      button={
        <>
          {mine ? <BookOpen size={15} /> : shownWorktree ? <GitBranch size={15} /> : <Boxes size={15} />}
          <span className="label">
            <span className="scope-name">{label}</span>
            {shown && (
              <span className="sub">
                {shown.name}
                {dirty(shown) > 0 && ` · ${dirty(shown)} uncommitted`}
              </span>
            )}
          </span>
          <ChevronsUpDown size={14} className="muted" />
        </>
      }
    >
      <MenuItem href={sameScreen('')} on={!scope && !shownWorktree} label="All projects" sub={current?.name} />
      <div className="menu-head">Projects</div>
      {projects.map((p) => {
        const home = p.worktrees.find((w) => w.home);
        const here = mine?.id === p.id;
        return (
          <Fragment key={p.id}>
            <MenuItem href={sameScreen(p.url)} on={here && !scope?.worktree} label={p.title} sub={home ? [home.name, wtNote(home)].filter(Boolean).join(' · ') : 'no worktree of its own'} />
            {p.worktrees.filter((w) => !w.home).map((w) => (
              <MenuItem key={w.name} nested href={sameScreen(w.url)} on={here && scope?.worktree === w.name} icon={<GitBranch size={12} className="muted" />} label={w.name} sub={wtNote(w)} />
            ))}
          </Fragment>
        );
      })}
      {others.length > 0 && <div className="menu-head">Other worktrees</div>}
      {others.map((w) => (
        <MenuItem key={w.name} href={worktreeUrl(w)} on={!scope && shownWorktree === w.name} label={w.name} sub={wtNote(w)} />
      ))}
    </Menu>
  );
}

function WorktreeSwitch({ list }: { list: Worktree[] }) {
  const here = useShown();
  return (
    <Menu
      label="The worktree shown"
      button={
        <>
          <GitBranch size={14} />
          <span className="label">{here?.name ?? 'worktree'}</span>
          <ChevronsUpDown size={14} className="muted" />
        </>
      }
    >
      {list.map((w) => (
        <MenuItem key={w.name} href={worktreeUrl(w)} on={w.name === here?.name} label={w.name} sub={wtNote(w)} />
      ))}
    </Menu>
  );
}

/** Whichever switch this notebook has. Its place is kept while the lists load, by what it was the
 * last time, so what is under it does not jump. */
function Switch() {
  const { data: pj } = useProjects();
  const { data: wts } = useWorktrees();
  const key = `yajna.switch:${notebookBase}`;
  const is = !pj || !wts ? null : pj.projects.length ? 'scope' : wts.length > 1 ? 'worktree' : 'none';
  useEffect(() => {
    if (is) keep(key, is);
  }, [key, is]);
  if (is === 'scope') return <ScopeSwitch projects={pj!.projects} others={pj!.others} />;
  if (is === 'worktree') return <WorktreeSwitch list={wts!} />;
  const before = is === null ? kept(key) : 'none';
  return before === 'scope' || before === 'worktree' ? <div className={`menu-button ${before} waiting`} /> : null;
}

/** The worktree on screen: the one named in the address, the project's home, or the served checkout. */
export function useShown(): Worktree | undefined {
  const { data: wts } = useWorktrees();
  const { data: pj } = useProjects();
  const current = wts?.find((w) => w.current);
  if (!scope) return shownWorktree ? wts?.find((w) => w.name === shownWorktree) : current;
  const mine = pj?.projects.find((p) => p.slug === scope!.slug);
  return mine?.worktrees.find((w) => (scope!.worktree ? w.name === scope!.worktree : w.home)) ?? current;
}

function NavItem({ to, icon, label, count, hot, on, close }: { to: string; icon: ReactNode; label: string; count?: number; hot?: string; on: boolean; close: () => void }) {
  return (
    <Link to={to} className="nav-item" aria-current={on ? 'page' : undefined} onNavigate={close}>
      {icon}
      <span className="label">{label}</span>
      {!!count && <span className={`count${hot ? ' hot' : ''}`} title={hot}>{count}</span>}
    </Link>
  );
}

const ICONS: Record<string, ReactNode> = {
  experiment: <FlaskConical size={16} />,
  run: <Layers size={16} />,
  protocol: <ListChecks size={16} />,
  review: <GitPullRequestArrow size={16} />,
  lesson: <GraduationCap size={16} />,
};

function Collections({ title, of, close }: { title: string; of: Overview['collections']; close: () => void }) {
  const route = useRoute();
  if (!of.length) return null;
  return (
    <>
      <div className="nav-head">{title}</div>
      {of.map((c) => (
        <NavItem key={c.type} to={`c/${c.type}`} icon={ICONS[c.type] ?? <FileText size={16} />} label={c.label} count={c.count} on={route.name === 'collection' && route.type === c.type} close={close} />
      ))}
    </>
  );
}

/** The drawer a phone opens the sidebar in: it holds the focus while it is open, and Escape closes
 * it and gives the focus back to the button that opened it. */
function useDrawer() {
  const [open, setOpen] = useState(false);
  const drawer = useRef<HTMLElement>(null);
  const opener = useRef<HTMLButtonElement>(null);
  const close = () => setOpen(false);
  useEffect(() => {
    if (!open) return;
    drawer.current?.querySelector<HTMLElement>('.nav-item')?.focus();
    const key = (e: KeyboardEvent) => {
      if (e.key !== 'Escape') return;
      setOpen(false);
      opener.current?.focus();
    };
    document.addEventListener('keydown', key);
    return () => document.removeEventListener('keydown', key);
  }, [open]);
  return { open, setOpen, close, drawer, opener };
}

export function Shell({ title, wide, children }: { title: string; wide?: boolean; children: ReactNode }) {
  const route = useRoute();
  const { data: info } = useInfo();
  const { data: ov, error: ovError } = useOverview();
  // a directory served alone (saarthi's node, `dir_router`) has files and changes only
  const notebook = !(ovError instanceof ApiError && ovError.status === 404);
  const onNode = useOnNode();
  const { data: pj } = useProjects();
  const here = useShown();
  const online = useOnline();
  const beside = useBeside().length > 0;
  const { open, setOpen, close, drawer, opener } = useDrawer();
  const name = ov?.namespace ?? info?.namespace ?? '';
  useEffect(() => {
    document.title = [title, name].filter((t, i, all) => t && all.indexOf(t) === i).join(' · ');
  }, [title, name]);
  const of = (kind: 'lab' | 'own') => (ov?.collections ?? []).filter((c) => c.type !== 'project' && !!c.lab_wide === (kind === 'lab'));
  return (
    <div className={`shell${open ? ' open' : ''}${beside ? ' with-panel' : ''}`}>
      <Loading />
      <aside className="sidebar" ref={drawer}>
        {onNode && <a href={`${nodeBase}/`} className="nav-item"><ArrowLeft size={16} /> <span className="label">All notebooks</span></a>}
        <div className="brand">
          <div className="brand-mark">{(name || 'y').slice(0, 1).toUpperCase()}</div>
          <div className="grow">
            <div className="brand-name">{name || ' '}</div>
            <div className="brand-sub">{ov ? `${ov.shape} notebook` : ' '}</div>
          </div>
        </div>
        <Switch />
        {notebook && <SearchBox onGo={close} />}
        <nav aria-label="The notebook">
          {notebook && <NavItem to="" icon={<House size={16} />} label={ov?.scope ? 'Home' : 'Overview'} on={route.name === 'home'} close={close} />}
          {notebook && <NavItem to="log" icon={<ScrollText size={16} />} label="Log" on={route.name === 'log'} close={close} />}
          {notebook && <NavItem to="tasks" icon={<ListChecks size={16} />} label="Tasks" count={ov?.tasks_open} on={route.name === 'tasks'} close={close} />}
          <NavItem to="changes" icon={<GitBranch size={16} />} label="Changes" count={here && dirty(here)} hot="Files not committed" on={route.name === 'changes'} close={close} />
          <NavItem to="files" icon={<FolderTree size={16} />} label="Files" on={route.name === 'files'} close={close} />
          {notebook && <NavItem to="reviews" icon={<GitPullRequestArrow size={16} />} label="Reviews" on={route.name === 'reviews' || route.name === 'review'} close={close} />}
          {notebook && <NavItem to="learn" icon={<GraduationCap size={16} />} label="Learn" on={route.name === 'learn' || route.name === 'lesson'} close={close} />}
          {ov && !ov.scope && ov.projects.length > 0 && <div className="nav-head">Projects</div>}
          {!ov?.scope &&
            ov?.projects.map((p) => {
              // a lab's project opens as its scope, from its own worktree (ADR-0043)
              const sc = pj?.projects.find((x) => x.id === p.id);
              return sc ? (
                <a key={p.id} href={at(sc.url)} className="nav-item">
                  <BookOpen size={16} />
                  <span className="label">{p.title}</span>
                  {p.needs > 0 && <span className="count hot" title="Waiting for you">{p.needs}</span>}
                </a>
              ) : (
                <NavItem key={p.id} to={`p/${p.id}`} icon={<BookOpen size={16} />} label={p.title} on={route.name === 'page' && route.id === p.id} close={close} />
              );
            })}
          <Collections title="Pages" of={of('own')} close={close} />
          <Collections title="Lab-wide" of={of('lab')} close={close} />
        </nav>
        <Appearance version={info?.version} />
      </aside>
      <div className="scrim" onClick={close} />
      <div className="main" inert={open}>
        <header className="topbar">
          <button ref={opener} type="button" className="icon-btn" onClick={() => setOpen(true)} aria-label="Open the menu" aria-expanded={open}>
            <MenuIcon size={20} />
          </button>
          <div className="title">
            {ov?.scope && title !== ov.scope.title && <span className="scope-chip">{ov.scope.slug ?? ov.scope.title}</span>}
            {title}
          </div>
          {notebook && route.name !== 'search' && (
            <Link to="search" className="icon-btn" aria-label="Search">
              <Search size={19} />
            </Link>
          )}
        </header>
        <main className={`content${wide ? ' wide' : ''}`}>
          {info?.refused && (
            <div className="banner" role="status">
              <Info size={15} />
              <span className="grow">Writing from here is off: {info.refused}.</span>
            </div>
          )}
          {children}
        </main>
      </div>
      <Beside />
      <Hover />
      {!online && <Reconnecting />}
    </div>
  );
}

/** The one line while the server cannot be reached. */
export const Reconnecting = () => (
  <div className="netline" role="status">
    <span className="dot" /> Reconnecting…
  </div>
);

const THEMES: { value: Theme; label: string; icon: ReactNode }[] = [
  { value: 'system', label: 'Match the system', icon: <Monitor size={14} /> },
  { value: 'light', label: 'Light', icon: <Sun size={14} /> },
  { value: 'dark', label: 'Dark', icon: <Moon size={14} /> },
];
const DENSITIES: { value: Density; label: string; icon: ReactNode }[] = [
  { value: 'comfortable', label: 'Comfortable', icon: <Rows2 size={14} /> },
  { value: 'compact', label: 'Compact', icon: <Rows3 size={14} /> },
];

/** The sidebar's foot: the version, light or dark, and on a desktop the density. */
function Appearance({ version }: { version?: string }) {
  const { theme, density } = useAppearance();
  return (
    <div className="appearance">
      <span className="density"><Segmented small label="Density" options={DENSITIES} value={density} onChange={setDensity} /></span>
      <Segmented small label="Appearance" options={THEMES} value={theme} onChange={setTheme} />
      <span className="version">{version ? `yajna ${version}` : ''}</span>
    </div>
  );
}
