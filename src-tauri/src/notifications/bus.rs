//! The freedesktop notification service, spoken to over one D-Bus connection on one thread with a
//! runtime of its own: showing one must never happen on the runtime that follows the board's
//! changes. The [`Desk`] decides; this only carries. Any number of notifications wait for a press
//! at the cost of an entry in its table.

use std::{collections::HashMap, sync::Arc, time::Duration, time::Instant};

use arlesh_core::push::model::{Action, PushEvent};
use futures_util::StreamExt;
use tokio::sync::{mpsc, oneshot};
use zbus::{zvariant::Value, Connection, MatchRule, Message, MessageStream};

#[cfg(test)]
mod tests;

use super::{
    desk::{Capabilities, Content, Desk, Effect, Open, Work},
    look::Setting,
    menu::Menu,
};
use crate::push_action::Answer;

const SERVICE: &str = "org.freedesktop.Notifications";
const PATH: &str = "/org/freedesktop/Notifications";
/// How long the service has to answer a call: a hung one must not stop the presses being heard.
const CALL: Duration = Duration::from_secs(5);
/// Signals held while a call is under way; a full queue would stall the connection.
const QUEUED: usize = 1024;

/// What the thread is told.
enum Command {
    Post(Box<PushEvent>),
    Answered(u64, Answer),
    Report(Box<PushEvent>, Action, Answer),
    Withdraw(String),
    Quit(oneshot::Sender<()>),
}

/// What the shell does for the thread.
pub trait Host: Send + 'static {
    /// Does what a press asks, away from this thread, and answers through [`Bus::answered`].
    fn press(&self, entry: u64, work: Work);
    /// The desktop's menu of notifications, closed before a window is opened under it.
    fn menu(&self) -> Arc<dyn Menu>;
    /// Opens something in the app.
    fn open(&self, open: Open);
    /// Opens the reply window for `event`'s text.
    fn compose(&self, event: PushEvent, action: Action);
    /// How a result is worded and how long it stays, as of now.
    fn setting(&self) -> Setting;
    /// The icon a notification carries.
    fn icon(&self) -> String;
}

/// A handle on the thread. Every call returns at once.
#[derive(Clone)]
pub struct Bus {
    commands: mpsc::UnboundedSender<Command>,
}

impl Bus {
    /// Starts the thread, whose presses and clicks `host` carries out. `host` is given the handle
    /// to answer through.
    pub fn spawn<H: Host>(host: impl FnOnce(Bus) -> H) -> std::io::Result<Self> {
        Self::spawn_on(None, host)
    }

    /// [`Self::spawn`] on the bus at `address` rather than the session's.
    fn spawn_on<H: Host>(
        address: Option<String>,
        host: impl FnOnce(Bus) -> H,
    ) -> std::io::Result<Self> {
        let (commands, queue) = mpsc::unbounded_channel();
        let bus = Self { commands };
        let host = host(bus.clone());
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?;
        std::thread::Builder::new()
            .name("notifications".to_owned())
            .spawn(move || runtime.block_on(run(queue, address, host)))?;
        Ok(bus)
    }

    /// Shows `event`, dressed with its buttons.
    pub fn post(&self, event: PushEvent) {
        self.send(Command::Post(Box::new(event)));
    }

    /// The press on the notification `entry` came to `answer`.
    pub fn answered(&self, entry: u64, answer: Answer) {
        self.send(Command::Answered(entry, answer));
    }

    /// The text the reply window sent for `event` came to `answer`: shown as a press's result.
    pub fn report(&self, event: PushEvent, action: Action, answer: Answer) {
        self.send(Command::Report(Box::new(event), action, answer));
    }

    /// Takes down the notification of `key`, overtaken by something done elsewhere.
    pub fn withdraw(&self, key: String) {
        self.send(Command::Withdraw(key));
    }

    /// Takes down the notifications with buttons, waiting up to `within` for it to be done.
    pub fn quit(&self, within: Duration) {
        let (done, mut heard) = oneshot::channel();
        self.send(Command::Quit(done));
        let until = Instant::now() + within;
        while heard.try_recv() == Err(oneshot::error::TryRecvError::Empty) && Instant::now() < until
        {
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    fn send(&self, command: Command) {
        if self.commands.send(command).is_err() {
            tracing::warn!("no thread to show a notification on");
        }
    }
}

/// The connection, with the signals of the service and of its name changing hands.
struct Link {
    connection: Connection,
    signals: MessageStream,
    owners: MessageStream,
}

async fn link(address: Option<&str>) -> zbus::Result<Link> {
    let connection = match address {
        Some(address) => zbus::connection::Builder::address(address)?.build().await?,
        None => Connection::session().await?,
    };
    let signals = MatchRule::builder()
        .msg_type(zbus::message::Type::Signal)
        .sender(SERVICE)?
        .interface(SERVICE)?
        .path(PATH)?
        .build();
    let owners = MatchRule::builder()
        .msg_type(zbus::message::Type::Signal)
        .sender("org.freedesktop.DBus")?
        .interface("org.freedesktop.DBus")?
        .member("NameOwnerChanged")?
        .arg(0, SERVICE)?
        .build();
    Ok(Link {
        signals: MessageStream::for_match_rule(signals, &connection, Some(QUEUED)).await?,
        owners: MessageStream::for_match_rule(owners, &connection, Some(QUEUED)).await?,
        connection,
    })
}

/// [`link`], with a failure logged.
async fn connect(address: Option<&str>) -> Option<Link> {
    link(address)
        .await
        .map_err(|error| {
            tracing::warn!(error = %error, "no notification service to show on");
        })
        .ok()
}

async fn call<B>(connection: &Connection, method: &str, body: &B) -> Option<Message>
where
    B: serde::Serialize + zbus::zvariant::DynamicType,
{
    let called = connection.call_method(Some(SERVICE), PATH, Some(SERVICE), method, body);
    match tokio::time::timeout(CALL, called).await {
        Ok(Ok(reply)) => Some(reply),
        Ok(Err(error)) => {
            tracing::warn!(error = %error, method, "the notification service refused a call");
            None
        }
        Err(_) => {
            tracing::warn!(method, "the notification service did not answer");
            None
        }
    }
}

/// What the service says it can do now.
async fn capabilities(connection: &Connection) -> Capabilities {
    let listed = call(connection, "GetCapabilities", &()).await;
    let listed: Vec<String> = listed
        .and_then(|reply| reply.body().deserialize().ok())
        .unwrap_or_default();
    let server = call(connection, "GetServerInformation", &()).await;
    let server: Option<(String, String, String, String)> =
        server.and_then(|reply| reply.body().deserialize().ok());
    let name = server.map(|(name, ..)| name).unwrap_or_default();
    Capabilities::of(&listed, &name)
}

async fn notify(
    connection: &Connection,
    icon: &str,
    replaces: u32,
    content: &Content,
) -> Option<u32> {
    let actions: Vec<&str> = content
        .actions
        .iter()
        .flat_map(|(key, label)| [key.as_str(), label.as_str()])
        .collect();
    let mut hints: HashMap<&str, Value<'_>> = HashMap::new();
    if let Some(hint) = content.reply_hint {
        hints.insert("x-kde-reply-placeholder-text", Value::from(hint));
    }
    let body = (
        content.summary.as_str(),
        replaces,
        icon,
        content.summary.as_str(),
        content.body.as_str(),
        actions,
        hints,
        -1_i32,
    );
    call(connection, "Notify", &body)
        .await?
        .body()
        .deserialize()
        .ok()
}

/// Closes the desktop's notification menu where there may be one, waiting for it to be done. A
/// failure only means the window may open underneath.
async fn close_menu(connection: &Connection, host: &impl Host) {
    if !capabilities(connection).await.quickshell {
        return;
    }
    let menu = host.menu();
    // Off this thread's runtime, which it would otherwise block.
    match tokio::task::spawn_blocking(move || menu.close()).await {
        Ok(Ok(())) => {}
        Ok(Err(error)) => {
            tracing::debug!(error = %error, "the notification menu was not closed")
        }
        Err(error) => {
            tracing::warn!(error = %error, "closing the notification menu did not finish")
        }
    }
}

async fn carry<H: Host>(effects: Vec<Effect>, connection: &Connection, desk: &mut Desk, host: &H) {
    for effect in effects {
        match effect {
            Effect::Notify {
                entry,
                replaces,
                content,
            } => match notify(connection, &host.icon(), replaces, &content).await {
                Some(id) => desk.shown(entry, id),
                None => desk.not_shown(entry),
            },
            Effect::Close(id) => {
                call(connection, "CloseNotification", &(id,)).await;
            }
            Effect::Press { entry, work } => host.press(entry, work),
            // The menu first: closing after, it would hand the keyboard back to the window that
            // had it before.
            Effect::Open(open) => {
                close_menu(connection, host).await;
                host.open(open);
            }
            Effect::Compose { event, action } => {
                close_menu(connection, host).await;
                host.compose(event, action);
            }
        }
    }
}

/// What a signal of the service means to the desk.
fn heard(signal: &Message, desk: &mut Desk) -> Vec<Effect> {
    let header = signal.header();
    let member = header.member().map(|member| member.as_str().to_owned());
    let body = signal.body();
    match member.as_deref() {
        Some("ActionInvoked") => body
            .deserialize::<(u32, String)>()
            .map(|(id, key)| desk.invoked(id, &key, Instant::now()))
            .unwrap_or_default(),
        Some("NotificationReplied") => body
            .deserialize::<(u32, String)>()
            .map(|(id, text)| desk.replied(id, &text, Instant::now()))
            .unwrap_or_default(),
        Some("NotificationClosed") => {
            // One that only expired may be kept in the service's history, where it can still be
            // pressed, and taken down.
            const EXPIRED: u32 = 1;
            if let Ok((id, reason)) = body.deserialize::<(u32, u32)>() {
                if reason != EXPIRED {
                    desk.closed(id);
                }
            }
            Vec::new()
        }
        _ => Vec::new(),
    }
}

/// What woke the thread.
enum Woke {
    Told(Option<Command>),
    Signal(Option<zbus::Result<Message>>),
    Owner,
    Timer,
}

async fn wake(queue: &mut mpsc::UnboundedReceiver<Command>, link: &mut Link, desk: &Desk) -> Woke {
    let expiry = desk.next_expiry(Instant::now());
    tokio::select! {
        // Signals first: a press already heard counts before its timer takes it down.
        biased;
        signal = link.signals.next() => Woke::Signal(signal),
        _ = link.owners.next() => Woke::Owner,
        command = queue.recv() => Woke::Told(command),
        () = tokio::time::sleep(expiry.unwrap_or_default()), if expiry.is_some() => Woke::Timer,
    }
}

async fn run<H: Host>(
    mut queue: mpsc::UnboundedReceiver<Command>,
    address: Option<String>,
    host: H,
) {
    let mut desk = Desk::default();
    let mut held: Option<Link> = None;
    loop {
        let woke = match held.as_mut() {
            Some(link) => wake(&mut queue, link, &desk).await,
            None => Woke::Told(queue.recv().await),
        };
        let effects = match woke {
            Woke::Told(None) => return,
            Woke::Told(Some(Command::Post(event))) => {
                if held.is_none() {
                    held = connect(address.as_deref()).await;
                }
                let Some(link) = held.as_ref() else { continue };
                let capabilities = capabilities(&link.connection).await;
                desk.post(*event, capabilities, Instant::now())
            }
            Woke::Told(Some(Command::Answered(entry, answer))) => {
                desk.answered(entry, &answer, host.setting(), Instant::now())
            }
            Woke::Told(Some(Command::Report(event, action, answer))) => {
                if held.is_none() {
                    held = connect(address.as_deref()).await;
                }
                let Some(link) = held.as_ref() else { continue };
                let capabilities = capabilities(&link.connection).await;
                let setting = host.setting();
                desk.report(
                    *event,
                    capabilities,
                    action,
                    &answer,
                    setting,
                    Instant::now(),
                )
            }
            Woke::Told(Some(Command::Withdraw(key))) => desk.withdraw(&key),
            Woke::Told(Some(Command::Quit(done))) => {
                if let Some(link) = held.as_ref() {
                    carry(desk.quit(), &link.connection, &mut desk, &host).await;
                }
                let _ = done.send(());
                Vec::new()
            }
            Woke::Signal(Some(Ok(signal))) => heard(&signal, &mut desk),
            Woke::Signal(Some(Err(error))) => {
                tracing::warn!(error = %error, "a notification signal could not be read");
                Vec::new()
            }
            Woke::Signal(None) => {
                // The connection is gone: the next notification opens another.
                held = None;
                desk.forget();
                Vec::new()
            }
            Woke::Owner => {
                desk.forget();
                Vec::new()
            }
            Woke::Timer => desk.expire(Instant::now()),
        };
        if let Some(link) = held.as_ref() {
            carry(effects, &link.connection, &mut desk, &host).await;
        }
    }
}
