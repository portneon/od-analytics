mod db;
mod ports;
mod sidecar;

use std::sync::Mutex;

use tauri::{Manager, WebviewUrl, WebviewWindowBuilder};
use tauri_plugin_shell::process::CommandChild;

/// Holds the embedded Postgres and backend sidecar handles for the lifetime of the
/// app, so ExitRequested can stop them cleanly instead of leaving orphaned
/// processes (see the packaging plan's risk section on sidecar lifecycle).
#[derive(Default)]
struct AppState {
    database: Mutex<Option<db::Database>>,
    backend: Mutex<Option<CommandChild>>,
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_dialog::init())
        .manage(AppState::default())
        .setup(|app| {
            // Registered unconditionally (not just in debug): this is the only sink for
            // the log::info!/log::error! calls below and in sidecar.rs, and release
            // builds are windows_subsystem = "windows" (see main.rs) so there's no
            // console to print to anyway -- tauri-plugin-log's default LogDir target is
            // what lets a failed startup be diagnosed at all, in CI or for a real user.
            app.handle().plugin(
                tauri_plugin_log::Builder::default()
                    .level(log::LevelFilter::Info)
                    .build(),
            )?;

            // Postgres init + backend boot (5-15s cold start on first run, per the
            // packaging plan) must not block the UI thread -- the splash window
            // (declared in tauri.conf.json, shown immediately) stays visible while
            // this runs on a plain OS thread, not Tauri's async runtime, since the
            // embedded-Postgres and health-check calls are blocking.
            let app_handle = app.handle().clone();
            std::thread::spawn(move || {
                if let Err(err) = start_backend(&app_handle) {
                    log::error!("startup failed: {err}");
                    let handle_for_error = app_handle.clone();
                    let _ = app_handle.run_on_main_thread(move || {
                        if let Some(splash) = handle_for_error.get_webview_window("splash") {
                            let _ = splash.eval("document.body.innerText = 'Failed to start -- see logs.';");
                        }
                    });
                }
            });

            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while building tauri application");

    app.run(|app_handle, event| {
        if let tauri::RunEvent::ExitRequested { .. } = event {
            cleanup(app_handle);
        }
    });
}

/// Picks ports, starts the embedded Postgres, starts the backend sidecar pointed
/// at it, then builds the real main window with the backend's base URL injected
/// via initialization_script -- guaranteeing frontend/src/services/api.ts sees
/// window.__API_BASE_URL__ before any of its own code runs, since that only
/// happens on a *freshly created* window's first load, never on an
/// already-showing one (eval() on an existing window would race the page's own
/// scripts instead). The splash window closes only once this succeeds.
fn start_backend(app_handle: &tauri::AppHandle) -> Result<(), Box<dyn std::error::Error>> {
    let app_data_dir = app_handle.path().app_data_dir()?;
    std::fs::create_dir_all(&app_data_dir)?;
    let storage_path = app_data_dir.join("storage").join("raw");
    std::fs::create_dir_all(&storage_path)?;

    let pg_port = ports::pick_port(54329);
    let backend_port = ports::pick_port(8743);

    let database = db::start(&app_data_dir, pg_port)?;
    let backend = sidecar::start(app_handle, backend_port, &database.url, &storage_path)?;

    {
        let state = app_handle.state::<AppState>();
        *state.database.lock().unwrap() = Some(database);
        *state.backend.lock().unwrap() = Some(backend.child);
    }

    let base_url = backend.base_url;
    let app_handle = app_handle.clone();
    app_handle.clone().run_on_main_thread(move || {
        let init_script = format!("window.__API_BASE_URL__ = {base_url:?};");
        let main_window = WebviewWindowBuilder::new(&app_handle, "main", WebviewUrl::App("index.html".into()))
            .title("Email Intelligence")
            .inner_size(1280.0, 800.0)
            .initialization_script(&init_script)
            .build();

        match main_window {
            Ok(_) => {
                if let Some(splash) = app_handle.get_webview_window("splash") {
                    let _ = splash.close();
                }
            }
            Err(err) => log::error!("failed to create main window: {err}"),
        }
    })?;

    Ok(())
}

/// Stops the backend sidecar and the embedded Postgres on app exit. Tested by
/// force-quitting the app and confirming no orphaned postgres/backend process
/// survives (see the packaging plan's verification section) -- a clean exit here
/// also means Postgres doesn't need WAL-replay crash recovery on next launch.
fn cleanup(app_handle: &tauri::AppHandle) {
    let state = app_handle.state::<AppState>();
    if let Some(child) = state.backend.lock().unwrap().take() {
        let _ = child.kill();
    }
    if let Some(database) = state.database.lock().unwrap().take() {
        let _ = database.postgres.stop();
    }
}
