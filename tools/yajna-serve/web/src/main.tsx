// The notebook's web app (ADR-0041).

import { StrictMode } from 'react';
import { createRoot } from 'react-dom/client';
import { QueryClientProvider } from '@tanstack/react-query';
import { queryClient, takeToken, useInfo } from './api';
import { HubHome, NodeHome } from './home';
import { RouterProvider, useRoute } from './router';
import { Changes } from './changes';
import { Files } from './files';
import { ReviewView } from './review';
import { SearchScreen } from './search';
import { Collection, LogScreen, Missing, Overview, PageView, Reviews, Tasks } from './screens';

function App() {
  const r = useRoute();
  const { data: info } = useInfo();
  switch (r.name) {
    case 'home':
      // a node's root: every notebook on the machine (ADR-0049)
      return !info ? null : info.hub ? <HubHome /> : info.node ? <NodeHome /> : <Overview />;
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
