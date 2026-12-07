// Plain window.confirm() is unreliable inside Tauri's native webview (WKWebView on
// macOS, WebView2 on Windows) -- it can silently no-op instead of showing a dialog,
// which looks like the button does nothing at all. Tauri's own dialog plugin is the
// supported way to get a real confirm dialog there; the web build (no Tauri runtime)
// keeps using window.confirm, which works fine in a real browser.
export async function confirmDialog(message: string): Promise<boolean> {
  if (typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window) {
    const { confirm } = await import('@tauri-apps/plugin-dialog')
    return confirm(message, { title: 'Confirm', kind: 'warning' })
  }
  return window.confirm(message)
}
