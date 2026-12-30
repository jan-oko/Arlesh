//! The reply window: a small window for the text of **Reply** or **Request changes** where the
//! notification service draws no field for it. The decisions are
//! [`crate::notifications::compose`]'s and the press is the notification's own.

use std::sync::{Arc, Mutex, MutexGuard};

use arlesh_core::{
    mindmap::model::MindmapLoad,
    push::model::{ActRequest, Action, PushEvent},
};
use tauri::{Manager, Runtime, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent};

use super::notifications::{bring_forward, linux};
use crate::{
    backend::AppBackend,
    error::WireError,
    notifications::{
        bus::Bus,
        compose::{self, Composer, Composing, Opening, ReplyView, SendResult},
        desk::Work,
        press, Notifications,
    },
    push_action::{Answer, Failure},
};

/// Its size: fixed, which is also what makes a tiling compositor float it.
const WIDTH: f64 = 520.0;
const HEIGHT: f64 = 420.0;

/// The reply windows of the app.
#[derive(Default)]
pub struct Replies(Mutex<Composer>);

impl Replies {
    fn composer(&self) -> MutexGuard<'_, Composer> {
        self.0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

/// Opens the window for `event`'s text, or brings forward the one already open for its wait.
pub(crate) fn open<R: Runtime>(app: &tauri::AppHandle<R>, event: PushEvent, action: Action) {
    let Some(replies) = app.try_state::<Replies>() else {
        return;
    };
    let opening = replies.composer().open(event, action);
    match opening {
        Opening::Raise(label) => {
            if let Some(window) = app.get_webview_window(&label) {
                bring_forward(&window);
            }
        }
        Opening::Build(label) => {
            if let Err(error) = build(app, &label) {
                tracing::warn!(error = %error, "could not open a reply window");
                closed(app, &label);
            }
        }
    }
}

fn build<R: Runtime>(app: &tauri::AppHandle<R>, label: &str) -> tauri::Result<()> {
    // The compositor finds a window by its title, so no two reply windows share one.
    let taken: Vec<String> = app
        .webview_windows()
        .iter()
        .filter(|(other, _)| !crate::windows::is_board_label(other))
        .filter_map(|(_, window)| window.title().ok())
        .collect();
    let title = compose::title_for(&super::windows::base_title(app), &taken);
    let url = WebviewUrl::App("index.html".into());
    let window = WebviewWindowBuilder::new(app, label, url)
        .title(title)
        .inner_size(WIDTH, HEIGHT)
        .min_inner_size(WIDTH, HEIGHT)
        .max_inner_size(WIDTH, HEIGHT)
        .resizable(false)
        .maximizable(false)
        .focused(true)
        .build()?;
    // A new window gets the keyboard by itself, except where something else is about to give it
    // back: a notification center closing after the press.
    bring_forward(&window);
    let (app, label) = (app.clone(), label.to_owned());
    window.on_window_event(move |event| {
        if matches!(event, WindowEvent::Destroyed) {
            closed(&app, &label);
        }
    });
    Ok(())
}

/// The window `label` went. With nothing sent and the wait still open, its notification comes back.
fn closed<R: Runtime>(app: &tauri::AppHandle<R>, label: &str) {
    let Some(composing) = app
        .try_state::<Replies>()
        .and_then(|replies| replies.composer().closed(label))
    else {
        return;
    };
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let Ok(load) = board(&app).await else {
            return;
        };
        let (view, basis) = compose::view_of(&load, &composing, String::new());
        if let Some(bus) = app.try_state::<Bus>().filter(|_| view.open) {
            let mut event = composing.event;
            event.content.basis = basis;
            bus.post(event);
        }
    });
}

/// The board the app holds.
async fn board<R: Runtime>(app: &tauri::AppHandle<R>) -> Result<MindmapLoad, WireError> {
    let backend = app
        .try_state::<AppBackend>()
        .ok_or_else(|| WireError::internal("the backend is not up yet"))?;
    let current = backend.current_board().await?;
    serde_json::from_str(current.load.get())
        .map_err(|error| WireError::internal(format!("could not read the board: {error}")))
}

fn composing<R: Runtime>(window: &WebviewWindow<R>) -> Result<Composing, WireError> {
    window
        .try_state::<Replies>()
        .and_then(|replies| replies.composer().get(window.label()))
        .ok_or_else(|| WireError::invalid_request("not a reply window"))
}

/// What the calling reply window shows, as the board has it now.
#[tauri::command]
pub async fn reply_window_view<R: Runtime>(
    window: WebviewWindow<R>,
) -> Result<ReplyView, WireError> {
    let composing = composing(&window)?;
    let app = window.app_handle();
    let load = board(app).await?;
    let replies = app
        .try_state::<Replies>()
        .ok_or_else(|| WireError::internal("no reply windows"))?;
    let mut composer = replies.composer();
    let draft = composer.draft_of(window.label());
    let (view, basis) = compose::view_of(&load, &composing, draft);
    if view.open {
        composer.read(window.label(), basis);
    }
    Ok(view)
}

/// Keeps what is typed, for the next window on the same wait should this one close unsent.
#[tauri::command]
pub fn reply_window_draft<R: Runtime>(window: WebviewWindow<R>, text: String) {
    if let Some(replies) = window.try_state::<Replies>() {
        replies.composer().draft(window.label(), text);
    }
}

/// Sends the text: the notification's own press. A send that lands closes the window and shows the
/// result, with its **Undo**, as a notification.
#[tauri::command]
pub async fn reply_window_send<R: Runtime>(
    window: WebviewWindow<R>,
    text: String,
) -> Result<SendResult, WireError> {
    if text.trim().is_empty() {
        return Ok(SendResult {
            sent: false,
            line: Some("Nothing was typed".to_owned()),
            gone: false,
        });
    }
    let composing = composing(&window)?;
    let app = window.app_handle().clone();
    let work = Work::Act(ActRequest {
        key: composing.event.key.clone(),
        action: composing.action,
        basis: composing.event.content.basis.clone(),
        text: Some(text.trim().to_owned()),
    });
    let pressing = app.clone();
    // On a task of its own, so a press that panics is answered as a failure.
    let pressed = tauri::async_runtime::spawn(async move {
        let service = pressing.try_state::<Arc<Notifications>>()?;
        let writer = linux::writer(&pressing)?;
        Some(press::perform(work, &writer, &service).await)
    });
    let answer = pressed.await.ok().flatten();
    let answer = answer.unwrap_or(Answer::Failed(Failure::Failed));
    let result = compose::result_of(&composing, &answer, linux::setting_of(&app));
    if result.sent {
        if let Some(replies) = app.try_state::<Replies>() {
            replies.composer().sent(window.label());
        }
        if let Some(bus) = app.try_state::<Bus>() {
            bus.report(composing.event, composing.action, answer);
        }
        if let Err(error) = window.destroy() {
            tracing::warn!(error = %error, "could not close a reply window");
        }
    }
    Ok(result)
}

/// **Cancel**: closes the window, which brings the notification back.
#[tauri::command]
pub fn reply_window_cancel<R: Runtime>(window: WebviewWindow<R>) {
    if let Err(error) = window.destroy() {
        tracing::warn!(error = %error, "could not close a reply window");
    }
}
