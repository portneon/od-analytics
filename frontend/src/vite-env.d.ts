/// <reference types="vite/client" />

interface ImportMetaEnv {
  readonly VITE_API_BASE_URL: string
}

interface ImportMeta {
  readonly env: ImportMetaEnv
}

interface Window {
  // Injected by the Tauri desktop shell before page scripts run -- see src/services/api.ts
  // and src/main.tsx. Absent in the web build.
  __API_BASE_URL__?: string
  __TAURI_INTERNALS__?: unknown
}
