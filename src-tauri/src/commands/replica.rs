//! What the shell tells the windows about the Replica (Client mode, ADR 0017): writes that were
//! taken back, and what a press cost.

use std::sync::Arc;

use arlesh_backend::replica::{
    paint::{ItemPaint, OnItem},
    pending::{OnPending, PendingNodes},
    queue::{DropReason, Dropped, OnDropped},
    ReplicaBackend,
};
use serde::Serialize;
use tauri::{Emitter, Manager, Runtime};

/// The event a window turns into one notice: some writes were not made.
pub const REPLICA_DROPPED: &str = "replica-dropped";

/// What the notice says.
#[derive(Serialize, Clone)]
struct DroppedPayload {
    count: usize,
    maybe_saved: usize,
    reason: &'static str,
}

/// A callback for the Replica that emits [`REPLICA_DROPPED`] to every window.
pub fn dropped_notifier<R: Runtime>(app: &tauri::AppHandle<R>) -> OnDropped {
    let app = app.clone();
    std::sync::Arc::new(move |dropped: Dropped| {
        let reason = match dropped.reason {
            DropReason::Refused => "refused",
            DropReason::Unreachable => "unreachable",
            DropReason::Differed => "differed",
            DropReason::Suspended => "suspended",
        };
        let payload = DroppedPayload {
            count: dropped.count,
            maybe_saved: dropped.maybe_saved,
            reason,
        };
        if let Err(error) = app.emit(REPLICA_DROPPED, payload) {
            tracing::warn!(error = %error, "could not tell the windows writes were taken back");
        }
    })
}

/// The event a window paints over its board at once: the node a press touched.
pub const BOARD_ITEM: &str = "board-item";

/// A callback for the Replica that emits [`BOARD_ITEM`] to every window.
pub fn item_notifier<R: Runtime>(app: &tauri::AppHandle<R>) -> OnItem {
    let app = app.clone();
    std::sync::Arc::new(move |item: &ItemPaint| {
        if let Err(error) = app.emit(BOARD_ITEM, item) {
            tracing::warn!(error = %error, "could not tell the windows what a press touched");
        }
    })
}

/// The event a window marks its nodes from: the nodes with writes that are not finished.
pub const BOARD_PENDING: &str = "board-pending";

/// A callback for the Replica that emits [`BOARD_PENDING`] to every window.
pub fn pending_notifier<R: Runtime>(app: &tauri::AppHandle<R>) -> OnPending {
    let app = app.clone();
    Arc::new(move |pending: &PendingNodes| {
        if let Err(error) = app.emit(BOARD_PENDING, pending) {
            tracing::warn!(error = %error, "could not tell the windows which nodes are unfinished");
        }
    })
}

/// The unfinished nodes, for a window that was not listening when they changed. `None` when the
/// app keeps no Replica.
#[tauri::command]
pub fn board_pending<R: Runtime>(app: tauri::AppHandle<R>) -> Option<PendingNodes> {
    app.try_state::<Arc<ReplicaBackend>>()
        .map(|replica| replica.pending())
}

/// What a window reports of a press: how long from the board event reaching it to its store
/// holding the change. Joins the Rust side's `arlesh::press` line in the app log, so one phone
/// build can be read end to end.
#[tauri::command]
pub fn report_press_timing(seq: u64, ipc_apply_ms: u64) {
    tracing::info!(target: "arlesh::press", seq, ipc_apply_ms, "press applied in the window");
}

/// What a window reports of the node a press painted ahead of the board: how long from the
/// `board-item` event reaching it to the frame that holds it having been drawn. `revision` joins it
/// to the "press item shown" line. `press_ms` runs from the key or pointer press to the same frame:
/// what the user waited.
#[tauri::command]
pub fn report_item_drawn(revision: u64, draw_ms: u64, press_ms: Option<u64>) {
    tracing::info!(
        target: "arlesh::press",
        revision,
        draw_ms,
        press_ms,
        "press item drawn in the window"
    );
}
