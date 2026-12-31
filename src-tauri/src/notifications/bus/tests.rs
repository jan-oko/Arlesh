//! The thread against a notification service of the test's own, on a private bus.

use std::{
    io::{BufRead, BufReader},
    process::{Child, Command as Process, Stdio},
    sync::{Arc, Mutex},
};

use arlesh_core::push::model::{ActOutcome, Action, Channel, Content as Dressing};
use zbus::{interface, object_server::SignalEmitter};

use super::*;
use crate::notifications::menu::{Dms, MenuError};

/// A bus of the test's own, ended with it.
struct Daemon {
    process: Child,
    address: String,
}

impl Drop for Daemon {
    fn drop(&mut self) {
        let _ = self.process.kill();
        let _ = self.process.wait();
    }
}

fn daemon() -> Daemon {
    let mut process = Process::new("dbus-daemon")
        .args(["--session", "--nofork", "--print-address"])
        .stdout(Stdio::piped())
        .spawn()
        .expect("dbus-daemon, which a Linux desktop and CI both have");
    let mut address = String::new();
    BufReader::new(process.stdout.take().unwrap())
        .read_line(&mut address)
        .unwrap();
    Daemon {
        process,
        address: address.trim().to_owned(),
    }
}

#[derive(Debug, Clone, PartialEq)]
enum Called {
    Notify(u32, Vec<String>),
    Close(u32),
}

#[derive(Clone, Default)]
struct Service {
    /// The name it gives itself.
    name: &'static str,
    calls: Arc<Mutex<Vec<Called>>>,
    /// How many notifications were new: a service never gives an id twice.
    made: Arc<Mutex<u32>>,
}

#[interface(name = "org.freedesktop.Notifications")]
impl Service {
    fn get_capabilities(&self) -> Vec<String> {
        ["actions", "inline-reply", "body-markup"]
            .map(String::from)
            .into()
    }

    fn get_server_information(&self) -> (String, String, String, String) {
        let name = if self.name.is_empty() {
            "Plasma"
        } else {
            self.name
        };
        (name.into(), "test".into(), "1".into(), "1.2".into())
    }

    #[allow(clippy::too_many_arguments)]
    fn notify(
        &self,
        _app: String,
        replaces: u32,
        _icon: String,
        _summary: String,
        _body: String,
        actions: Vec<String>,
        _hints: HashMap<String, zbus::zvariant::OwnedValue>,
        _expire: i32,
    ) -> u32 {
        self.calls
            .lock()
            .unwrap()
            .push(Called::Notify(replaces, actions));
        if replaces != 0 {
            return replaces;
        }
        let mut made = self.made.lock().unwrap();
        *made += 1;
        *made
    }

    fn close_notification(&self, id: u32) {
        self.calls.lock().unwrap().push(Called::Close(id));
    }

    #[zbus(signal)]
    async fn action_invoked(emitter: &SignalEmitter<'_>, id: u32, key: &str) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn notification_replied(
        emitter: &SignalEmitter<'_>,
        id: u32,
        text: &str,
    ) -> zbus::Result<()>;
}

struct Recorder(mpsc::UnboundedSender<(Option<u64>, Option<Work>, Option<Open>)>);

impl Host for Recorder {
    fn press(&self, entry: u64, work: Work) {
        let _ = self.0.send((Some(entry), Some(work), None));
    }

    fn menu(&self) -> Arc<dyn Menu> {
        Arc::new(Dms::default())
    }

    fn open(&self, open: Open) {
        let _ = self.0.send((None, None, Some(open)));
    }

    fn compose(&self, _event: PushEvent, _action: Action) {}

    fn setting(&self) -> Setting {
        Setting {
            stays: Duration::from_millis(100),
            local: true,
        }
    }

    fn icon(&self) -> String {
        String::new()
    }
}

type Heard = mpsc::UnboundedReceiver<(Option<u64>, Option<Work>, Option<Open>)>;

/// The next thing the thread asked of its host, failing rather than waiting for ever.
#[track_caller]
fn next(
    heard: &mut Heard,
) -> impl std::future::Future<Output = (Option<u64>, Option<Work>, Option<Open>)> + '_ {
    let from = std::panic::Location::caller();
    async move {
        tokio::time::timeout(Duration::from_secs(5), heard.recv())
            .await
            .unwrap_or_else(|_| panic!("nothing heard at {from}"))
            .unwrap()
    }
}

async fn calls(service: &Service, count: usize) -> Vec<Called> {
    for _ in 0..500 {
        if service.calls.lock().unwrap().len() >= count {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    service.calls.lock().unwrap().clone()
}

fn event(key: &str, channel: Channel, actions: &[Action]) -> PushEvent {
    PushEvent {
        key: key.into(),
        value: String::new(),
        channel,
        task: Some("task-1".into()),
        title: Some("Fix it".into()),
        content: Dressing {
            actions: actions.to_vec(),
            ..Dressing::default()
        },
    }
}

fn actions_of(call: &Called) -> Vec<&str> {
    match call {
        Called::Notify(_, actions) => actions.iter().step_by(2).map(String::as_str).collect(),
        Called::Close(_) => Vec::new(),
    }
}

#[tokio::test]
async fn a_press_and_a_reply_are_heard_answered_and_taken_down() {
    let daemon = daemon();
    let service = Service::default();
    let server = zbus::connection::Builder::address(daemon.address.as_str())
        .unwrap()
        .serve_at(PATH, service.clone())
        .unwrap()
        .name(SERVICE)
        .unwrap()
        .build()
        .await
        .unwrap();
    let emitter = server
        .object_server()
        .interface::<_, Service>(PATH)
        .await
        .unwrap();
    let emitter = emitter.signal_emitter();
    let (heard, mut presses) = mpsc::unbounded_channel();
    let bus = Bus::spawn_on(Some(daemon.address.clone()), |_| Recorder(heard)).unwrap();

    bus.post(event("overdue:1", Channel::TaskOverdue, &[Action::Done]));
    let shown = calls(&service, 1).await;
    assert_eq!(actions_of(&shown[0]), ["default", "arlesh-done"]);

    Service::action_invoked(emitter, 1, "default")
        .await
        .unwrap();
    let (_, _, open) = next(&mut presses).await;
    assert_eq!(open, Some(Open::Item("task-1".into())));

    Service::action_invoked(emitter, 1, "arlesh-done")
        .await
        .unwrap();
    let (entry, work, _) = next(&mut presses).await;
    assert!(matches!(work, Some(Work::Act(act)) if act.action == Action::Done));
    let done = ActOutcome::Done {
        note: None,
        step: Some("g1".into()),
    };
    bus.answered(entry.unwrap(), Answer::Answered(done));
    // Sending…, the result, and the close once it has stayed its time.
    let after = calls(&service, 4).await;
    assert_eq!(actions_of(&after[2]), ["default", "arlesh-undo"]);
    assert_eq!(after[3], Called::Close(1));

    bus.post(event(
        "question:w",
        Channel::AgentQuestion,
        &[Action::Reply],
    ));
    calls(&service, 5).await;
    Service::notification_replied(emitter, 2, "yes")
        .await
        .unwrap();
    let (_, work, _) = next(&mut presses).await;
    assert!(matches!(work, Some(Work::Act(act)) if act.text.as_deref() == Some("yes")));
    calls(&service, 6).await;

    let quitting = bus.clone();
    tokio::task::spawn_blocking(move || quitting.quit(Duration::from_secs(5)))
        .await
        .unwrap();
    assert!(calls(&service, 7).await.contains(&Called::Close(2)));
}

/// What happened, in order: the menu asked to close, and what the host was asked to do.
type Log = Arc<Mutex<Vec<&'static str>>>;

struct FakeMenu(Log);

impl Menu for FakeMenu {
    fn close(&self) -> Result<(), MenuError> {
        self.0.lock().unwrap().push("close menu");
        // A menu that will not close: the window opens all the same.
        Err(MenuError::Slow)
    }
}

struct Logging(Log);

impl Host for Logging {
    fn press(&self, _entry: u64, _work: Work) {
        self.0.lock().unwrap().push("press");
    }

    fn menu(&self) -> Arc<dyn Menu> {
        Arc::new(FakeMenu(Arc::clone(&self.0)))
    }

    fn open(&self, _open: Open) {
        self.0.lock().unwrap().push("open");
    }

    fn compose(&self, _event: PushEvent, _action: Action) {
        self.0.lock().unwrap().push("compose");
    }

    fn setting(&self) -> Setting {
        Setting {
            stays: Duration::from_secs(5),
            local: true,
        }
    }

    fn icon(&self) -> String {
        String::new()
    }
}

/// Presses the body of a task's notification, **Reply** on a question's and **Done** on the task's,
/// on a service named `name`, and answers what the app did.
async fn pressed_on(name: &'static str, expected: usize) -> Vec<&'static str> {
    let daemon = daemon();
    let service = Service {
        name,
        ..Service::default()
    };
    let server = zbus::connection::Builder::address(daemon.address.as_str())
        .unwrap()
        .serve_at(PATH, service.clone())
        .unwrap()
        .name(SERVICE)
        .unwrap()
        .build()
        .await
        .unwrap();
    let emitter = server
        .object_server()
        .interface::<_, Service>(PATH)
        .await
        .unwrap();
    let emitter = emitter.signal_emitter();
    let log = Log::default();
    let host = Logging(Arc::clone(&log));
    let bus = Bus::spawn_on(Some(daemon.address.clone()), |_| host).unwrap();

    bus.post(event("overdue:1", Channel::TaskOverdue, &[Action::Done]));
    calls(&service, 1).await;
    // A service with no text field for a reply, so **Reply** asks for the window.
    bus.post(event(
        "question:w",
        Channel::AgentQuestion,
        &[Action::Reply],
    ));
    calls(&service, 2).await;
    for (id, key) in [(1, "default"), (2, "arlesh-reply"), (1, "arlesh-done")] {
        Service::action_invoked(emitter, id, key).await.unwrap();
    }
    for _ in 0..500 {
        if log.lock().unwrap().len() >= expected {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    let done = log.lock().unwrap().clone();
    done
}

#[tokio::test]
async fn the_menu_is_closed_before_a_press_opens_a_window_and_for_no_other() {
    assert_eq!(
        pressed_on("quickshell", 5).await,
        ["close menu", "open", "close menu", "compose", "press"]
    );
}
