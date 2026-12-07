import { StrictMode } from 'react'
import { createRoot } from 'react-dom/client'
import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { BrowserRouter, HashRouter } from 'react-router-dom'
import './index.css'
import App from './App'
import { ErrorBoundary } from './components/ErrorBoundary'

const queryClient = new QueryClient({
  defaultOptions: {
    queries: {
      retry: 1,
      staleTime: 30_000,
      refetchOnWindowFocus: false,
    },
  },
})

// Tauri serves the app over its own asset protocol (tauri://, http://tauri.localhost),
// not a real path-routing HTTP server -- a deep link like /datasets/123 has no file to
// serve on reload. HashRouter keeps routing entirely client-side, avoiding that. The web
// deployment (Render) has a real SPA rewrite rule, so it keeps using BrowserRouter.
const Router = typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window ? HashRouter : BrowserRouter

createRoot(document.getElementById('root')!).render(
  <StrictMode>
    <ErrorBoundary>
      <QueryClientProvider client={queryClient}>
        <Router>
          <App />
        </Router>
      </QueryClientProvider>
    </ErrorBoundary>
  </StrictMode>,
)
