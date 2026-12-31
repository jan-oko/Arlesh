//! Tauri's side of desktop notifications: the system's notification service as the deliverer, the
//! tap on the change events every window is already told, and the two commands the settings page
//! calls. The decisions are [`crate::notifications`] and the core's rules; nothing here decides.

use std::{path::Path, sync::Arc, time::Duration};

use arlesh_core::push::model::Channel;
use tauri::{Emitter, Manager, Runtime, State};

#[cfg(all(desktop, not(target_os = "linux")))]
use crate::notifications::{Deliver, Notice, OwnThread};
use crate::{
    backend::{mindmap::BoardPort, revision::BoardChange, AppBackend},
    commands::client_mode::ClientModeState,
    error::WireError,
    notifications::{Followed, Notifications, Switch},
};

/// How long to wait before asking again for a board that could not be had.
const RETRY: Duration = Duration::from_secs(10);

/// The event a click on an agent's question raises for the page: `{"task": "task-12", "wait": "<id>"}`. The page
/// shows a List tab on the Review preset with that Task selected (`src/api/notifications.ts`).
#[cfg(desktop)]
const OPEN_REVIEW_EVENT: &str = "arlesh-open-review";

/// What [`OPEN_REVIEW_EVENT`] carries.
#[cfg(desktop)]
#[derive(Clone, serde::Serialize)]
struct OpenReview {
    task: String,
    wait: Option<String>,
}

/// Raises the app's window. The first window is the one that answers (a notification belongs to
/// the app, not to a window), so several windows never open a tab twice; a window hidden in the
/// tray is shown.
#[cfg(desktop)]
fn raise<R: Runtime>(app: &tauri::AppHandle<R>) -> Option<tauri::WebviewWindow<R>> {
    let windows = super::windows::board_windows_of(app);
    let window = windows
        .get(crate::windows::BOOTSTRAP_LABEL)
        .or_else(|| windows.values().next());
    let Some(window) = window else {
        tracing::warn!("a notification was clicked with no window to show");
        return None;
    };
    bring_forward(window);
    Some(window.clone())
}

/// Shows `window` and takes the user to it, workspace and all.
#[cfg(desktop)]
pub(crate) fn bring_forward<R: Runtime>(window: &tauri::WebviewWindow<R>) {
    if let Err(error) = super::tray::show_window(window) {
        tracing::warn!(error = %error, "could not raise a window");
    }
    #[cfg(target_os = "linux")]
    if let Some(compositor) = crate::compositor::Hyprland::of_this_session() {
        let window = window.clone();
        // On a thread of its own: a window just shown takes a moment to be listed.
        let asked = std::thread::Builder::new()
            .name("raise".to_owned())
            .spawn(move || {
                let title = window.title().unwrap_or_default();
                let pause = || std::thread::sleep(crate::compositor::BETWEEN);
                let focused =
                    crate::compositor::focus(&compositor, std::process::id(), &title, pause);
                if let Err(error) = focused {
                    tracing::warn!(error = %error, "the compositor would not focus the window");
                    if let Err(error) = window.set_focus() {
                        tracing::warn!(error = %error, "could not focus the window");
                    }
                }
            });
        if let Err(error) = asked {
            tracing::warn!(error = %error, "no thread to ask the compositor on");
        }
    }
}

/// Raises the app's window and tells its page to show the Review list at `task`, focusing `wait`'s
/// box.
#[cfg(desktop)]
fn open_review<R: Runtime>(app: &tauri::AppHandle<R>, task: &str, wait: Option<&str>) {
    let Some(window) = raise(app) else {
        return;
    };
    let payload = OpenReview {
        task: task.to_owned(),
        wait: wait.map(str::to_owned),
    };
    if let Err(error) = window.emit(OPEN_REVIEW_EVENT, payload) {
        tracing::warn!(error = %error, "could not tell the window to open the Review list");
    }
}

/// Shows notices through Tauri's notification plugin: no click or button is reported through it on
/// the desktop, so a notice shown this way opens nothing (macOS and Windows).
#[cfg(all(desktop, not(target_os = "linux")))]
struct SystemNotices<R: Runtime>(tauri::AppHandle<R>);

#[cfg(all(desktop, not(target_os = "linux")))]
impl<R: Runtime> Deliver for SystemNotices<R> {
    fn show(&self, notice: &Notice) {
        use tauri_plugin_notification::NotificationExt;
        if let Err(error) = self
            .0
            .notification()
            .builder()
            .title(&notice.title)
            .body(&notice.text)
            .show()
        {
            tracing::warn!(error = %error, channel = notice.channel.as_str(), "could not show a notification");
        }
    }
}

/// Linux's delivery: each notice is dressed with its buttons off the board and handed to the thread
/// that speaks to the notification service. See [`crate::notifications::bus`].
#[cfg(all(desktop, target_os = "linux"))]
pub(crate) mod linux {
    use std::{sync::Arc, time::Duration};

    use arlesh_core::{
        mindmap::model::MindmapLoad,
        push::{
            model::{Action, Channel, PushEvent},
            rules::{actions, message},
        },
    };
    use tauri::{Emitter, Manager, Runtime};
    use tokio::sync::mpsc;

    use super::{open_review, raise};
    use crate::{
        backend::AppBackend,
        client_mode::settings::Mode,
        commands::client_mode::ClientModeState,
        notifications::{
            bus::{Bus, Host},
            desk::{Open, Work},
            look::Setting,
            menu::{Dms, Menu},
            press::{self, Writer},
            Deliver, Notice, Notifications,
        },
        push_action::{Answer, Failure},
    };

    /// The event that selects a Task or Commitment in the page's active tab.
    const OPEN_ITEM_EVENT: &str = "arlesh-open-item";
    /// How long quitting waits for the notifications with buttons to be taken down.
    const QUIT: Duration = Duration::from_secs(1);

    #[derive(Clone, serde::Serialize)]
    struct OpenItem {
        task: String,
    }

    /// What the dressing task is told.
    enum Told {
        Show(Box<PushEvent>),
        Withdraw(String),
    }

    /// Hands notices to the dressing task, in order, so that a withdrawal never overtakes the
    /// notification it takes down. Never blocks.
    struct Notices(mpsc::UnboundedSender<Told>);

    impl Deliver for Notices {
        fn show(&self, notice: &Notice) {
            let event = Box::new(notice.event.clone());
            if self.0.send(Told::Show(event)).is_err() {
                tracing::warn!("nothing to show a notification with");
            }
        }

        fn withdraw(&self, key: &str) {
            if self.0.send(Told::Withdraw(key.to_owned())).is_err() {
                tracing::warn!("nothing to take a notification down with");
            }
        }
    }

    struct Shell<R: Runtime> {
        app: tauri::AppHandle<R>,
        bus: Bus,
    }

    /// Where this device writes: its own database, or the server it is a client of.
    pub(crate) fn writer<R: Runtime>(app: &tauri::AppHandle<R>) -> Option<Writer> {
        #[cfg(feature = "standalone")]
        if let Some(backend) = app.try_state::<Arc<crate::backend::sqlite::SqliteBackend>>() {
            return Some(Writer::Local(Arc::clone(&backend)));
        }
        let state = app.try_state::<ClientModeState>()?;
        matches!(state.mode(), Mode::Client { .. })
            .then(|| Writer::Server(state.app_dir().to_path_buf()))
    }

    /// How a result is worded and how long it stays on this device, as of now.
    pub(crate) fn setting_of<R: Runtime>(app: &tauri::AppHandle<R>) -> Setting {
        let seconds = app
            .try_state::<Arc<Notifications>>()
            .map_or(crate::notifications::DEFAULT_RESULT_SECONDS, |service| {
                service.result_seconds()
            });
        Setting {
            stays: Duration::from_secs(seconds.into()),
            local: writer(app).is_some_and(|writer| writer.is_local()),
        }
    }

    impl<R: Runtime> Host for Shell<R> {
        fn compose(&self, event: PushEvent, action: Action) {
            let app = self.app.clone();
            // Building a window waits for the main thread, which this thread must not.
            tauri::async_runtime::spawn(async move {
                crate::commands::reply_window::open(&app, event, action);
            });
        }

        fn press(&self, entry: u64, work: Work) {
            let (app, bus) = (self.app.clone(), self.bus.clone());
            tauri::async_runtime::spawn(async move {
                let pressed = tauri::async_runtime::spawn(async move {
                    let service = app.try_state::<Arc<Notifications>>()?;
                    let writer = writer(&app)?;
                    Some(press::perform(work, &writer, &service).await)
                });
                // A press that panicked is answered as a failure, so it can be tried again.
                let answer = pressed.await.ok().flatten();
                bus.answered(entry, answer.unwrap_or(Answer::Failed(Failure::Failed)));
            });
        }

        fn menu(&self) -> Arc<dyn Menu> {
            Arc::new(Dms::default())
        }

        fn open(&self, open: Open) {
            match open {
                Open::Review { task, wait } => open_review(&self.app, &task, wait.as_deref()),
                Open::Window => {
                    raise(&self.app);
                }
                Open::Item(task) => {
                    let Some(window) = raise(&self.app) else {
                        return;
                    };
                    if let Err(error) = window.emit(OPEN_ITEM_EVENT, OpenItem { task }) {
                        tracing::warn!(error = %error, "could not tell the window what to open");
                    }
                }
            }
        }

        fn setting(&self) -> Setting {
            setting_of(&self.app)
        }

        fn icon(&self) -> String {
            self.app.config().identifier.clone()
        }
    }

    /// Gives `event` its buttons and, for an agent's wait, its text, as the server does for a
    /// phone, off the board this device holds. One that cannot be read is shown bare.
    async fn dress<R: Runtime>(app: &tauri::AppHandle<R>, event: &mut PushEvent) {
        let Some(backend) = app.try_state::<AppBackend>() else {
            return;
        };
        let board = match backend.current_board().await {
            Ok(board) => board,
            Err(error) => {
                tracing::warn!(error = ?error, "no board to read a notification's buttons off");
                return;
            }
        };
        let load: MindmapLoad = match serde_json::from_str(board.load.get()) {
            Ok(load) => load,
            Err(error) => {
                tracing::warn!(error = %error, "the board could not be read for buttons");
                return;
            }
        };
        let locks = if event.channel == Channel::CapacityLocked {
            match backend.list_agents().await {
                Ok(overview) => actions::hand_locks_of(&overview),
                Err(error) => {
                    tracing::warn!(error = ?error, "no agents to offer Unlock by");
                    Vec::new()
                }
            }
        } else {
            Vec::new()
        };
        message::dress(event, &load, &locks);
    }

    /// The thread that speaks to the notification service, and the deliverer that feeds it.
    pub(super) fn start<R: Runtime>(
        app: &tauri::AppHandle<R>,
    ) -> std::io::Result<(Arc<dyn Deliver>, Bus)> {
        let handle = app.clone();
        let bus = Bus::spawn(move |bus| Shell { app: handle, bus })?;
        let (notices, mut queue) = mpsc::unbounded_channel::<Told>();
        let (app, shown) = (app.clone(), bus.clone());
        tauri::async_runtime::spawn(async move {
            while let Some(told) = queue.recv().await {
                match told {
                    Told::Show(mut event) => {
                        dress(&app, &mut event).await;
                        shown.post(*event);
                    }
                    Told::Withdraw(key) => shown.withdraw(key),
                }
            }
        });
        Ok((Arc::new(Notices(notices)), bus))
    }

    pub(super) fn quit<R: Runtime>(app: &tauri::AppHandle<R>) {
        if let Some(bus) = app.try_state::<Bus>() {
            bus.quit(QUIT);
        }
    }
}

/// How often the service looks for what time alone brings.
#[cfg(desktop)]
const TICK: Duration = Duration::from_secs(60);

/// Starts the notification service: managed for the windows' commands, and loading the first board
/// (which counts as told) as soon as the backend can give one. Desktop only; a phone is told by
/// FCM.
#[cfg(desktop)]
pub fn install<R: Runtime>(app: &tauri::AppHandle<R>, app_dir: &Path) {
    #[cfg(target_os = "linux")]
    let deliver = match linux::start(app) {
        Ok((deliver, bus)) => {
            app.manage(bus);
            app.manage(super::reply_window::Replies::default());
            deliver
        }
        Err(error) => {
            tracing::warn!(error = %error, "no thread for notifications; none will be shown");
            return;
        }
    };
    #[cfg(not(target_os = "linux"))]
    let deliver: Arc<dyn Deliver> = match OwnThread::spawn(SystemNotices(app.clone())) {
        Ok(deliver) => Arc::new(deliver),
        Err(error) => {
            tracing::warn!(error = %error, "no thread for notifications; none will be shown");
            return;
        }
    };
    let service = Arc::new(Notifications::new(app_dir, deliver));
    app.manage(Arc::clone(&service));
    tauri::async_runtime::spawn(async move {
        let mut ticks = tokio::time::interval(TICK);
        loop {
            ticks.tick().await;
            service.tick();
        }
    });
    load_board(app.clone(), true);
}

/// Takes down the notifications whose buttons nothing would hear once the app has gone.
pub fn quit<R: Runtime>(app: &tauri::AppHandle<R>) {
    #[cfg(all(desktop, target_os = "linux"))]
    linux::quit(app);
    #[cfg(not(all(desktop, target_os = "linux")))]
    let _ = app;
}

/// Tells the service of a change event. Called wherever a window is told of one, once, so several
/// windows never show one notification twice.
pub fn follow<R: Runtime>(app: &tauri::AppHandle<R>, change: &BoardChange) {
    let Some(service) = app.try_state::<Arc<Notifications>>() else {
        return;
    };
    if service.on_change(change) == Followed::NeedsBoard {
        load_board(app.clone(), false);
    }
}

/// Fetches the latest publication for the service. At startup it asks again until the backend
/// answers (a server that is not up yet); after a gap it asks once.
fn load_board<R: Runtime>(app: tauri::AppHandle<R>, until_answered: bool) {
    tauri::async_runtime::spawn(async move {
        let Some(service) = app.try_state::<Arc<Notifications>>() else {
            return;
        };
        if !service.begin_load() {
            return;
        }
        loop {
            let backend = app.try_state::<AppBackend>();
            let board = match backend {
                Some(backend) => backend.current_board().await,
                None => Err(WireError::internal("the backend is not up yet")),
            };
            match board {
                Ok(board) => {
                    service.load(&board);
                    // The start: ask about what came due while the app was closed.
                    if until_answered {
                        tauri::async_runtime::spawn(catch_up(app.clone()));
                    }
                    break;
                }
                Err(error) if until_answered => {
                    tracing::debug!(error = ?error, "no board for notifications yet");
                    tokio::time::sleep(RETRY).await;
                }
                Err(error) => {
                    tracing::warn!(error = ?error, "could not load the board for notifications");
                    break;
                }
            }
        }
        service.end_load();
    });
}

/// Hands the service a board it may ask about missed Commitments from. In Client mode the board
/// the app shows at first is the one kept from the last run, so this asks the server itself, and
/// goes on asking until it answers: one judged meanwhile is not asked about.
async fn catch_up<R: Runtime>(app: tauri::AppHandle<R>) {
    loop {
        let server = app
            .try_state::<ClientModeState>()
            .and_then(|state| state.server().cloned());
        let board = match (server, app.try_state::<AppBackend>()) {
            (Some(server), _) => server.current_board().await,
            (None, Some(backend)) => backend.current_board().await,
            (None, None) => Err(WireError::internal("the backend is not up yet")),
        };
        match board {
            Ok(board) => {
                if let Some(service) = app.try_state::<Arc<Notifications>>() {
                    service.catch_up(&board);
                }
                return;
            }
            Err(error) => {
                tracing::debug!(error = ?error, "no board for missed Commitments yet");
                tokio::time::sleep(RETRY).await;
            }
        }
    }
}

/// Every notification event and whether this device shows it.
#[tauri::command]
pub fn notification_switches<R: Runtime>(app: tauri::AppHandle<R>) -> Vec<Switch> {
    app.try_state::<Arc<Notifications>>()
        .map(|service| service.switches())
        .unwrap_or_default()
}

/// Switches one event on or off for this device.
#[tauri::command]
pub fn set_notification_enabled(
    service: State<'_, Arc<Notifications>>,
    channel: Channel,
    enabled: bool,
) -> Result<(), WireError> {
    service
        .set_enabled(channel, enabled)
        .map_err(|error| WireError::internal(format!("could not save the switch: {error}")))
}

/// How many seconds a result of a button stays; `None` where notifications have no buttons.
#[tauri::command]
pub fn notification_result_seconds<R: Runtime>(app: tauri::AppHandle<R>) -> Option<u32> {
    if !cfg!(target_os = "linux") {
        return None;
    }
    app.try_state::<Arc<Notifications>>()
        .map(|service| service.result_seconds())
}

/// Keeps how long a result stays on this device.
#[tauri::command]
pub fn set_notification_result_seconds(
    service: State<'_, Arc<Notifications>>,
    seconds: u32,
) -> Result<(), WireError> {
    service
        .set_result_seconds(seconds)
        .map_err(|error| WireError::internal(format!("could not save the setting: {error}")))
}

/// How many minutes **Ask later** waits; `None` where notifications have no buttons.
#[tauri::command]
pub fn notification_snooze_minutes<R: Runtime>(app: tauri::AppHandle<R>) -> Option<i64> {
    if !cfg!(target_os = "linux") {
        return None;
    }
    app.try_state::<Arc<Notifications>>()
        .map(|service| service.snooze_minutes())
}

/// Keeps this device's snooze time.
#[tauri::command]
pub fn set_notification_snooze_minutes(
    service: State<'_, Arc<Notifications>>,
    minutes: i64,
) -> Result<(), WireError> {
    service
        .set_snooze_minutes(minutes)
        .map_err(|error| WireError::internal(format!("could not save the setting: {error}")))
}
