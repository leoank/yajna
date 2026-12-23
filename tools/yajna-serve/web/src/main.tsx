// The notebook's web app (ADR-0041).

import { Component, StrictMode, type ReactNode } from 'react';
import { createRoot } from 'react-dom/client';
import { QueryClientProvider } from '@tanstack/react-query';
import { queryClient, takeToken, useInfo } from './api';
import { LessonView } from './lesson';
import { Learn } from './learn';
import { HubHome, NodeHome } from './home';
import { RouterProvider, useRoute, type Route } from './router';
import { Shell } from './Shell';
import { Failed } from './parts';
import { Changes } from './changes';
import { Files } from './files';
import { ReviewView } from './review';
import { SearchScreen } from './search';
import { Reviews } from './reviews';
import { Collection, LogScreen, Missing, Overview, PageView, Tasks } from './screens';

/** A screen that throws shows what failed inside the shell, so the rest of the app stays
 * reachable; another route starts afresh. */
class Guard extends Component<{ route: Route; children: ReactNode }, { error: Error | null }> {
  state = { error: null as Error | null };
  static getDerivedStateFromError(error: Error) {
    return { error };
  }
  componentDidUpdate(before: { route: Route }) {
    if (before.route !== this.props.route && this.state.error) this.setState({ error: null });
  }
  render() {
    if (!this.state.error) return this.props.children;
    return (
      <Shell title="Something went wrong">
        <Failed error={this.state.error} retry={() => this.setState({ error: null })} />
      </Shell>
    );
  }
}

function App() {
  const r = useRoute();
  return (
    <Guard route={r}>
      <Screen r={r} />
    </Guard>
  );
}

function Screen({ r }: { r: Route }) {
  const { data: info, error, refetch } = useInfo();
  switch (r.name) {
    case 'home':
      // a node's root: every notebook on the machine (ADR-0049)
      if (!info) return error ? <main className="content"><Failed error={error} retry={() => void refetch()} /></main> : null;
      return info.serves === 'hub' ? <HubHome /> : info.serves === 'node' ? <NodeHome /> : <Overview />;
    case 'page':
      return <PageView key={r.id} id={r.id} />;
    case 'collection':
      return <Collection key={r.type} type={r.type} />;
    case 'log':
      return <LogScreen />;
    case 'tasks':
      return <Tasks />;
    case 'reviews':
      return <Reviews />;
    case 'review':
      return <ReviewView key={r.id} id={r.id} search={r.search} />;
    case 'learn':
      return <Learn search={r.search} />;
    case 'lesson':
      return <LessonView key={r.id} id={r.id} />;
    case 'changes':
      return <Changes search={r.search} />;
    case 'files':
      return <Files key={r.path} path={r.path} />;
    case 'search':
      return <SearchScreen q={r.q} />;
    default:
      return <Missing path={r.path} />;
  }
}

takeToken();
createRoot(document.getElementById('root')!).render(
  <StrictMode>
    <QueryClientProvider client={queryClient}>
      <RouterProvider>
        <App />
      </RouterProvider>
    </QueryClientProvider>
  </StrictMode>,
);
