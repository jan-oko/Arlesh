//! Tauri commands for the mode the app runs in: the first-run chooser, Settings → Server, and the
//! top bar's mode and reachability. See `docs/spec/client-mode.md`.
//!
//! Switching mode saves the choice and restarts the app, so each run is wholly one mode: a
//! Standalone run holds the database and serves the MCP, a Client run does neither, and nothing
//! has to be torn down in between.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use serde::Serialize;
use tauri::Manager;
use tauri::{Emitter, Runtime, State};

use crate::{
    backend::http::{
        compatibility, Connection, Health, HttpBackend, ReadOnlyReason, ServerStatus, StatusNotify,
        API_VERSION,
    },
    client_mode::{
        settings::{self, Mode, Startup},
        vault,
    },
    error::WireError,
};

/// The Tauri event every window hears when the server's status changes, carrying the new
/// [`ServerStatus`]. Must match `SERVER_STATUS_CHANGED` in `src/api/client-mode.ts`.
pub const SERVER_STATUS_CHANGED: &str = "server-status-changed";

/// What this run is: its mode, whether to ask the first-run question, and the server's link.
pub struct ClientModeState {
    app_dir: PathBuf,
    mode: Mode,
    first_run: Mutex<bool>,
    server: Option<Arc<HttpBackend>>,
}

impl ClientModeState {
    /// The mode this run started in.
    pub(crate) fn mode(&self) -> &Mode {
        &self.mode
    }

    /// The app's data directory, where the mode and the server's token are kept.
    pub(crate) fn app_dir(&self) -> &std::path::Path {
        &self.app_dir
    }

    /// The state of a run started as `startup` says, with `server` in Client mode.
    pub fn new(app_dir: PathBuf, startup: Startup, server: Option<Arc<HttpBackend>>) -> Self {
        Self {
            app_dir,
            mode: startup.mode,
            first_run: Mutex::new(startup.first_run),
            server,
        }
    }

    /// The link to the server, in Client mode (the Devices commands use it).
    pub fn server(&self) -> Option<&Arc<HttpBackend>> {
        self.server.as_ref()
    }

    fn first_run(&self) -> std::sync::MutexGuard<'_, bool> {
        self.first_run
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

/// What the windows show about the mode.
#[derive(Debug, Clone, Serialize)]
pub struct ModeStatus {
    /// `standalone` or `client`.
    pub mode: &'static str,
    /// Whether to show the first-run chooser.
    pub first_run: bool,
    /// The server, in Client mode.
    pub server: Option<ServerStatus>,
    /// The API version this app speaks.
    pub api_version: u32,
    /// Whether this build can run Standalone.
    pub standalone_available: bool,
}

/// What testing a server found.
#[derive(Debug, Clone, Serialize)]
pub struct ServerCheck {
    /// What its `/health` answered.
    pub health: Health,
    /// Why this app could not write to it, or `None` when it could.
    pub read_only: Option<ReadOnlyReason>,
}

/// The mode, the first-run question and the server's status.
#[tauri::command]
pub fn mode_status(state: State<'_, ClientModeState>) -> ModeStatus {
    ModeStatus {
        mode: match state.mode {
            Mode::Standalone => "standalone",
            Mode::Client { .. } => "client",
        },
        first_run: *state.first_run(),
        server: state.server.as_ref().map(|server| server.status()),
        api_version: API_VERSION,
        standalone_available: cfg!(feature = "standalone"),
    }
}

/// Whether a keychain is there to keep a token in. Without one, the token can be kept in a file
/// only the user can read, once they agree.
#[tauri::command]
pub fn keychain_available() -> bool {
    vault::keychain_available()
}

/// Checks a server before switching to it: that `url` answers, that `token` is one it issued, and
/// which API it speaks. Changes nothing.
#[tauri::command]
pub async fn test_server(url: String, token: String) -> Result<ServerCheck, WireError> {
    let probe = HttpBackend::new(Connection::new(url, token), Arc::new(|_| {}))?;
    let health = probe.check_health().await?;
    Ok(ServerCheck {
        read_only: compatibility(health.api_version),
        health,
    })
}

/// Switches this device to Client mode against `url`: checks the server as [`test_server`] does,
/// keeps `token` (in the keychain, or in the file when `token_in_file`), saves the choice and
/// restarts. A server this app could not write to is refused, naming the side to update.
#[tauri::command]
pub async fn connect_to_server<R: Runtime>(
    app: tauri::AppHandle<R>,
    state: State<'_, ClientModeState>,
    url: String,
    token: String,
    token_in_file: bool,
) -> Result<(), WireError> {
    let check = test_server(url.clone(), token.clone()).await?;
    if let Some(reason) = check.read_only {
        return Err(crate::backend::http::read_only_error(reason));
    }
    let url = Connection::new(url, "").url;
    vault::store(&state.app_dir, &url, &token, token_in_file)
        .map_err(|error| WireError::internal(error.to_string()))?;
    save(&state, &Mode::Client { url, token_in_file })?;
    restart(&app).await
}

/// Runs this device Standalone: the first-run chooser's *This device only*, or Settings → Server
/// switching back. Restarts when the app is running as a Client; the local database was left
/// untouched while it was.
#[tauri::command]
pub async fn use_standalone<R: Runtime>(
    app: tauri::AppHandle<R>,
    state: State<'_, ClientModeState>,
) -> Result<(), WireError> {
    save(&state, &Mode::Standalone)?;
    *state.first_run() = false;
    if matches!(state.mode, Mode::Client { .. }) {
        restart(&app).await?;
    }
    Ok(())
}

/// Starts the app again so it comes up in the mode just saved. A desktop re-executes its binary;
/// on Android that only exits the app, so the activity is asked to start a new process (see
/// `MainActivity.restartApp`).
#[cfg(not(target_os = "android"))]
pub(crate) async fn restart<R: Runtime>(app: &tauri::AppHandle<R>) -> Result<(), WireError> {
    app.restart()
}

#[cfg(target_os = "android")]
pub(crate) async fn restart<R: Runtime>(app: &tauri::AppHandle<R>) -> Result<(), WireError> {
    use std::time::Duration;

    let window = app
        .webview_windows()
        .into_values()
        .next()
        .ok_or_else(|| WireError::internal("no window to restart the app from"))?;
    // `exec` only queues the closure for the main thread and returns, so the outcome comes back
    // over a channel: a restart that did not happen is an error the person sees, not a log line.
    // A restart that did happen kills this process, and the answer is never read.
    let (sender, receiver) = tokio::sync::oneshot::channel::<Result<(), String>>();
    window
        .with_webview(move |webview| {
            webview.jni_handle().exec(move |env, activity, _| {
                let outcome = match env.call_method(activity, "restartApp", "()V", &[]) {
                    Ok(_) => Ok(()),
                    Err(error) => {
                        // Leave the exception pending and the next JNI call fails with it.
                        let _ = env.exception_clear();
                        tracing::error!(error = %error, "the app could not be restarted");
                        Err(error.to_string())
                    }
                };
                let _ = sender.send(outcome);
            });
        })
        .map_err(|error| WireError::internal(format!("could not restart the app: {error}")))?;
    match tokio::time::timeout(Duration::from_secs(10), receiver).await {
        Ok(Ok(Ok(()))) => Ok(()),
        Ok(Ok(Err(error))) => Err(WireError::internal(format!(
            "could not restart the app: {error}; close and reopen it to use the new setting"
        ))),
        Ok(Err(_)) | Err(_) => Err(WireError::internal(
            "the app did not restart; close and reopen it to use the new setting",
        )),
    }
}

fn save(state: &ClientModeState, mode: &Mode) -> Result<(), WireError> {
    settings::write(&state.app_dir, mode)
        .map_err(|error| WireError::internal(format!("could not save the mode setting: {error}")))
}

/// A [`StatusNotify`] that tells every window the server's new status.
pub fn status_notifier<R: Runtime>(app: &tauri::AppHandle<R>) -> StatusNotify {
    let app = app.clone();
    Arc::new(move |status: &ServerStatus| {
        if let Err(error) = app.emit(SERVER_STATUS_CHANGED, status) {
            tracing::warn!(error = %error, "could not tell the windows the server's status");
        }
    })
}

/// Keeps the board the Replica last confirmed, for the next start, when the app quits normally.
/// The Replica answers within a few seconds or the cache is left as it was.
pub fn save_board_on_quit<R: Runtime>(app: &tauri::AppHandle<R>) {
    let Some(replica) = app.try_state::<Arc<crate::backend::replica::ReplicaBackend>>() else {
        return;
    };
    let replica = Arc::clone(&replica);
    tauri::async_runtime::block_on(replica.save_board());
}

/// Holds no connection while the app is in the background: the Replica stops following the server
/// when the app is suspended (keeping its confirmed board for the next start, as a quit does) and
/// takes a whole board in again when it is resumed. Standalone has no Replica to stop.
#[cfg(mobile)]
pub fn on_lifecycle<R: Runtime>(window: &tauri::Window<R>, event: &tauri::WindowEvent) {
    let Some(replica) = window
        .app_handle()
        .try_state::<Arc<crate::backend::replica::ReplicaBackend>>()
    else {
        return;
    };
    match event {
        tauri::WindowEvent::Suspended => {
            // A phone never quits, so a suspend keeps the board as a quit does: asked on the
            // runtime, never waited for on the UI thread, and the Replica is told to stop first.
            let replica = Arc::clone(&replica);
            tauri::async_runtime::spawn(async move {
                // Stopping first takes the pending writes back (and says so); the board kept is then
                // the one the server confirmed.
                replica.suspend();
                replica.save_board().await;
            });
        }
        tauri::WindowEvent::Resumed => replica.resume(),
        _ => {}
    }
}
