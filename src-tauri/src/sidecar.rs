use std::collections::HashMap;
use std::path::Path;
use std::time::{Duration, Instant};

use tauri::{AppHandle, Manager};
use tauri_plugin_shell::process::{CommandChild, CommandEvent};
use tauri_plugin_shell::ShellExt;

pub struct Backend {
    pub child: CommandChild,
    pub base_url: String,
}

/// Spawns the PyInstaller-built backend (backend/packaging/backend.spec,
/// --onedir, staged by CI under src-tauri/binaries/backend/ and bundled as a
/// plain Tauri resource -- not the `sidecar`/externalBin mechanism, which only
/// handles a single file and can't carry --onedir's supporting libs along with
/// it) with everything it needs passed as env vars -- no .env file is shipped or
/// written; see backend/app/core/config.py, which already reads env vars ahead
/// of any env file. Blocks until the backend's existing /health endpoint
/// responds, or returns an error after a timeout.
pub fn start(
    app: &AppHandle,
    port: u16,
    database_url: &str,
    storage_path: &Path,
) -> Result<Backend, Box<dyn std::error::Error>> {
    let exe_name = if cfg!(windows) {
        "email-intel-backend.exe"
    } else {
        "email-intel-backend"
    };
    let backend_path = app
        .path()
        .resource_dir()?
        .join("binaries")
        .join("backend")
        .join(exe_name);
    let mut env = HashMap::new();
    env.insert("PORT".to_string(), port.to_string());
    env.insert("DATABASE_URL".to_string(), database_url.to_string());
    env.insert("STORAGE_USE_LOCAL_FS".to_string(), "true".to_string());
    env.insert(
        "LOCAL_STORAGE_PATH".to_string(),
        storage_path.display().to_string(),
    );
    env.insert("APP_ENV".to_string(), "production".to_string());
    // Tauri's actual webview origins. backend/app/main.py's dev-only
    // allow_origin_regex only fires for APP_ENV=="development", so these must be
    // listed explicitly or every API call from the webview gets blocked by CORS.
    env.insert(
        "CORS_ORIGINS".to_string(),
        "tauri://localhost,http://tauri.localhost".to_string(),
    );
    // LLM_PROVIDER intentionally left unset -> backend/app/ai/provider.py's
    // NoOpProvider fallback, per the user's decision to keep the AI Analyst tab
    // optional and safe offline.

    let (mut rx, child) = app.shell().command(backend_path).envs(env).spawn()?;

    // Surface backend stdout/stderr through the Rust log instead of letting it
    // vanish -- the only way to see a backend crash/traceback during development
    // or when debugging a user's report.
    tauri::async_runtime::spawn(async move {
        while let Some(event) = rx.recv().await {
            match event {
                CommandEvent::Stdout(line) => log::info!("[backend] {}", String::from_utf8_lossy(&line)),
                CommandEvent::Stderr(line) => log::warn!("[backend] {}", String::from_utf8_lossy(&line)),
                CommandEvent::Error(err) => log::error!("[backend] {err}"),
                CommandEvent::Terminated(payload) => {
                    log::warn!("[backend] exited: {payload:?}");
                    break;
                }
                _ => {}
            }
        }
    });

    let base_url = format!("http://127.0.0.1:{port}/api/v1");
    wait_for_health(port)?;

    Ok(Backend { child, base_url })
}

fn wait_for_health(port: u16) -> Result<(), Box<dyn std::error::Error>> {
    let url = format!("http://127.0.0.1:{port}/health");
    // Measured directly (this machine): a truly fresh first run (new Postgres
    // extraction + initdb + PyInstaller --onedir cold start) is normally ~5-10s, but
    // one run under disk/CPU contention took 44s -- and on Windows specifically,
    // Defender's first-touch scan of the hundreds of files PyInstaller/Postgres just
    // extracted is a well-known source of further delay outside our control. 120s
    // gives real headroom above the worst case actually observed, without hanging
    // forever on a genuinely broken launch.
    const TIMEOUT_SECS: u64 = 120;
    let deadline = Instant::now() + Duration::from_secs(TIMEOUT_SECS);
    loop {
        if let Ok(response) = ureq::get(&url).call() {
            if response.status() == 200 {
                return Ok(());
            }
        }
        if Instant::now() >= deadline {
            return Err(format!("backend did not become healthy within {TIMEOUT_SECS}s ({url})").into());
        }
        std::thread::sleep(Duration::from_millis(300));
    }
}
