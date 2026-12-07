"""Entrypoint for the packaged desktop build: Tauri spawns this as a sidecar process
(see src-tauri/src/sidecar.rs). Mirrors backend/start.sh's
`uvicorn app.main:app --port ${PORT}`, with two differences needed only in the
packaged app:

- Binds to 127.0.0.1, not 0.0.0.0 -- the desktop app never needs this reachable
  off-box, only from the Tauri webview on the same machine.
- Imports the ASGI app object directly instead of the "app.main:app" import-string
  form uvicorn normally resolves itself, since PyInstaller's frozen import
  machinery doesn't reliably re-resolve dotted import strings at runtime the way a
  normal installed package does.
"""

import os

import uvicorn

from app.main import app

if __name__ == "__main__":
    port = int(os.environ.get("PORT", "8000"))
    uvicorn.run(app, host="127.0.0.1", port=port, log_level="info")
