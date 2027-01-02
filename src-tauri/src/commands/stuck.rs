//! The shell's half of the stuck-change warning (`docs/spec/client-mode.md`, *A change that gets
//! stuck*): telling the windows, asking before a quit would lose changes, and restarting.
//!
//! Nothing here waits on the Replica's queue, which is what is stuck: it reads the ledger the
//! Replica keeps beside it.

use std::{path::PathBuf, sync::Arc};

use arlesh_backend::replica::{
    stuck::{OnStuck, StuckReport},
    ReplicaBackend,
};
use serde::{Deserialize, Serialize};
use tauri::{Emitter, Manager, Runtime};

use crate::error::WireError;

/// The event the windows draw the warning from.
pub const STUCK_CHANGES: &str = "stuck-changes";

/// The event one window is asked to confirm a quit by.
#[cfg(desktop)]
const QUIT_ASKED: &str = "stuck-quit-asked";

/// Where a restart says what it left unsaved, for the next start to tell.
const NOTE_FILE: &str = "restart-note.json";

/// What a restart that lost changes tells the next start.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RestartNote {
    /// Changes that were not saved.
    pub lost: usize,
    /// Changes the server may have.
    pub maybe_saved: usize,
}

/// A callback for the Replica that emits [`STUCK_CHANGES`] to every window.
pub fn stuck_notifier<R: Runtime>(app: &tauri::AppHandle<R>) -> OnStuck {
    let app = app.clone();
    Arc::new(move |report: &StuckReport| {
        if let Err(error) = app.emit(STUCK_CHANGES, report) {
            tracing::warn!(error = %error, "could not tell the windows a change is stuck");
        }
    })
}

/// The warning as it stands, for a window that was not listening when it came up. `None` when the
/// app keeps no Replica.
#[tauri::command]
pub fn stuck_changes<R: Runtime>(app: tauri::AppHandle<R>) -> Option<StuckReport> {
    app.try_state::<Arc<ReplicaBackend>>()
        .map(|replica| replica.stuck())
}

/// While a change is stuck, asks a window to confirm before the app is left. `false` when nothing
/// is stuck, or there is no window to ask: the caller goes on and quits.
#[cfg(desktop)]
pub fn ask_before_quitting<R: Runtime>(app: &tauri::AppHandle<R>) -> bool {
    let stuck = app
        .try_state::<Arc<ReplicaBackend>>()
        .and_then(|replica| replica.stuck_loss())
        .is_some();
    if !stuck {
        return false;
    }
    let windows = crate::commands::windows::board_windows_of(app);
    let asked = windows
        .values()
        .find(|window| window.is_focused().unwrap_or(false))
        .or_else(|| windows.values().next());
    let Some(window) = asked else {
        return false;
    };
    // The tray's Quit may come with every window hidden: the question has to be seen.
    if let Err(error) = crate::commands::tray::show_window(window) {
        tracing::warn!(error = %error, "could not show the window to ask about quitting");
    }
    match app.emit_to(window.label(), QUIT_ASKED, ()) {
        Ok(()) => true,
        Err(error) => {
            tracing::warn!(error = %error, "could not ask about quitting");
            false
        }
    }
}

/// Quits although a change is stuck: what the dialog's Quit does.
#[cfg(desktop)]
#[tauri::command]
pub fn quit_losing_changes(app: tauri::AppHandle) {
    crate::commands::tray::quit_now(&app);
}

fn note_path<R: Runtime>(app: &tauri::AppHandle<R>) -> Option<PathBuf> {
    app.path()
        .app_data_dir()
        .ok()
        .map(|directory| directory.join(NOTE_FILE))
}

/// Restarts the app although a change is stuck, leaving the next start a note of what was lost.
#[tauri::command]
pub async fn restart_losing_changes<R: Runtime>(
    app: tauri::AppHandle<R>,
) -> Result<(), WireError> {
    let lost = app
        .try_state::<Arc<ReplicaBackend>>()
        .and_then(|replica| replica.stuck_loss());
    if let (Some((lost, maybe_saved)), Some(path)) = (lost, note_path(&app)) {
        let note = RestartNote { lost, maybe_saved };
        let written = serde_json::to_vec(&note)
            .map_err(std::io::Error::from)
            .and_then(|body| std::fs::write(path, body));
        if let Err(error) = written {
            tracing::warn!(error = %error, "could not note what the restart loses");
        }
    }
    #[cfg(desktop)]
    crate::commands::tray::leaving(&app);
    crate::commands::client_mode::restart(&app).await
}

/// What the last restart said it lost, once.
#[tauri::command]
pub fn take_restart_note<R: Runtime>(app: tauri::AppHandle<R>) -> Option<RestartNote> {
    let path = note_path(&app)?;
    let body = std::fs::read(&path).ok()?;
    if let Err(error) = std::fs::remove_file(&path) {
        tracing::warn!(error = %error, "could not remove the restart note");
    }
    serde_json::from_slice(&body).ok()
}
