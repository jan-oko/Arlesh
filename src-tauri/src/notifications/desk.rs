//! The notifications this device has on screen, and what to do about each thing that happens to
//! them: a press, a typed reply, a close, an answer, a timer. Pure: it says what to draw, close and
//! send, and [`bus`](super::bus) does it. See `docs/spec/notifications.md`, *Buttons on the
//! desktop* and *A press on the desktop*.

use std::time::{Duration, Instant};

use arlesh_core::push::{
    model::{ActRequest, Action, Channel, PushEvent},
    rules::commitments::MISSED_KEY,
};

use super::{
    look::{self, Button, Card, Look, Setting},
    notice_for,
};

#[cfg(test)]
mod tests;

/// The service's action for a click on the notification itself.
const DEFAULT_KEY: &str = "default";
/// The KDE extension's action: a text field in the notification.
pub const INLINE_REPLY_KEY: &str = "inline-reply";
const UNDO_KEY: &str = "arlesh-undo";
/// The most notifications held: beyond it the oldest is forgotten, and its buttons do nothing.
const HELD: usize = 200;

/// What the notification service can do, of what matters here.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Capabilities {
    /// It runs a notification's actions.
    pub actions: bool,
    /// It draws a text field for an inline reply.
    pub inline_reply: bool,
    /// It reads the body as markup.
    pub markup: bool,
    /// It is quickshell's, so a shell's menu of notifications may have to be closed.
    pub quickshell: bool,
}

impl Capabilities {
    /// What the service named `server`, listing `capabilities`, can do. Quickshell advertises
    /// inline replies and takes the action out of the button row, but the shell built on it has to
    /// draw the field, so it is not taken at its word.
    pub fn of(capabilities: &[String], server: &str) -> Self {
        let has = |name: &str| capabilities.iter().any(|each| each == name);
        Self {
            actions: has("actions"),
            inline_reply: has(INLINE_REPLY_KEY) && server != "quickshell",
            markup: has("body-markup"),
            quickshell: server == "quickshell",
        }
    }
}

/// One notification to show: the title is the app's name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Content {
    /// The title.
    pub summary: String,
    /// The text.
    pub body: String,
    /// `(key, label)` of each action, in order.
    pub actions: Vec<(String, String)>,
    /// What the inline reply's field asks for.
    pub reply_hint: Option<&'static str>,
}

/// What a press asks to be done.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Work {
    /// A button of the board's.
    Act(ActRequest),
    /// **Ask later** on the Commitment the key names.
    AskLater(String),
    /// **Undo**: of the step, or with none of an **Ask later**.
    Undo {
        /// The notification's key.
        key: String,
        /// The step the press named.
        step: Option<String>,
    },
}

/// What a click opens in the app.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Open {
    /// The Review list at a Task, focusing one wait's box.
    Review {
        /// The Task, keyed as the board keys it.
        task: String,
        /// The question or review.
        wait: Option<String>,
    },
    /// A Task or Commitment, selected in the active tab.
    Item(String),
    /// The app's window and nothing more.
    Window,
}

/// Something to do about the notifications.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Effect {
    /// Show `content`, in place of the service's notification `replaces` (0: a new one), and tell
    /// the desk the id it got with [`Desk::shown`].
    Notify {
        /// Which of the desk's notifications this is.
        entry: u64,
        /// The service's id to replace.
        replaces: u32,
        /// What to show.
        content: Content,
    },
    /// Take down the service's notification.
    Close(u32),
    /// Do what a press asks, and give the desk the answer with [`Desk::answered`].
    Press {
        /// Which of the desk's notifications was pressed.
        entry: u64,
        /// What it asks.
        work: Work,
    },
    /// Open something in the app.
    Open(Open),
    /// Open the reply window for the text `action` needs, where the service has no field for it.
    Compose {
        /// The notification pressed.
        event: PushEvent,
        /// **Reply** or **Request changes**.
        action: Action,
    },
}

#[derive(Debug)]
struct Entry {
    number: u64,
    card: Card,
    capabilities: Capabilities,
    /// The service's id, once it has one.
    id: Option<u32>,
    drawn: Vec<Button>,
    /// The one of them labelled *Try again*.
    retry: Option<Button>,
    /// A typed text nothing has taken yet.
    typed: Option<String>,
    /// The button a press is under way for.
    pressed: Option<Button>,
    goes_at: Option<Instant>,
    /// Whether what is up is the outcome of a press, which stays its own time.
    holds: bool,
    /// The id a press was made on, whose close is the service's doing and not the user's.
    closing: Option<u32>,
}

/// The notifications on screen.
#[derive(Debug, Default)]
pub struct Desk {
    entries: Vec<Entry>,
    next: u64,
}

fn label(action: Action, merges: bool) -> &'static str {
    match action {
        Action::Done => "Done",
        Action::Start => "Start",
        Action::Skip => "Skip",
        Action::Pause => "Pause",
        Action::Kept => "Kept",
        Action::Broken => "Broken",
        Action::AskLater => "Ask later",
        Action::Approve if merges => "Approve and merge",
        Action::Approve => "Approve",
        Action::RequestChanges => "Request changes",
        Action::Reply => "Reply",
        Action::Unlock => "Unlock",
    }
}

fn key_of(button: Button) -> String {
    match button {
        Button::Press(action) => format!("arlesh-{}", action.as_str()),
        Button::Undo => UNDO_KEY.to_owned(),
    }
}

/// `text` as a service that reads markup shows it unchanged.
fn escaped(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

impl Entry {
    /// Whether pressing `button` asks for a text: only *Try again* sends the one already typed.
    fn asks_text(&self, button: Button, retry: Option<Button>) -> bool {
        button.needs_text() && !(retry == Some(button) && self.typed.is_some())
    }

    /// What to show of this entry as `look` has it.
    fn content(&self, look: &Look) -> Content {
        let event = &self.card.event;
        let notice = notice_for(event);
        let typed = self.typed.as_ref().map(|text| format!("You wrote: {text}"));
        let unsent = look
            .unsent
            .as_ref()
            .map(|text| format!("Your staged answer was not sent: {text}"));
        let cut = event
            .content
            .cut
            .then(|| "Cut short. Open Arlesh to read all of it.".to_owned());
        let lines: Vec<String> = [
            look.line.clone(),
            typed,
            unsent,
            Some(notice.text),
            event.content.body.clone(),
            cut,
        ]
        .into_iter()
        .flatten()
        .collect();
        let body = lines.join("\n");
        let (actions, reply_hint) = self.actions(look);
        Content {
            summary: notice.title,
            body: if self.capabilities.markup {
                escaped(&body)
            } else {
                body
            },
            actions,
            reply_hint,
        }
    }

    /// The actions of `look`. Any notification with buttons carries **Open** first: without a
    /// default action some services run the first button on a click on the body.
    fn actions(&self, look: &Look) -> (Vec<(String, String)>, Option<&'static str>) {
        // A question, and the count of missed Commitments, open something with no button at all.
        let asks =
            self.card.event.channel == Channel::AgentQuestion || self.card.event.key == MISSED_KEY;
        if !self.capabilities.actions || (look.buttons.is_empty() && !asks) {
            return (Vec::new(), None);
        }
        let mut actions = vec![(DEFAULT_KEY.to_owned(), "Open".to_owned())];
        let mut hint = None;
        for button in &look.buttons {
            let retry = look.retry == Some(*button);
            let asks_text = self.asks_text(*button, look.retry);
            let name = match button {
                Button::Undo => "Undo",
                Button::Press(action) => label(*action, self.card.event.content.merges),
            };
            let name = if retry { "Try again" } else { name };
            if asks_text && self.capabilities.inline_reply {
                hint = Some(match button {
                    Button::Press(Action::Reply) => "Your answer",
                    _ => "What should change?",
                });
                actions.push((INLINE_REPLY_KEY.to_owned(), name.to_owned()));
            } else if asks_text {
                actions.push((key_of(*button), format!("{name}…")));
            } else {
                actions.push((key_of(*button), name.to_owned()));
            }
        }
        (actions, hint)
    }

    /// Draws `look`, in place of what is shown.
    fn draw(&mut self, look: &Look, now: Instant) -> Effect {
        self.drawn.clone_from(&look.buttons);
        self.retry = look.retry;
        self.holds = look.goes_after.is_some() || look.buttons.contains(&Button::Undo);
        self.goes_at = look.goes_after.map(|after| now + after);
        Effect::Notify {
            entry: self.number,
            replaces: self.id.unwrap_or(0),
            content: self.content(look),
        }
    }

    fn open(&self) -> Open {
        let notice = notice_for(&self.card.event);
        if let Some(target) = notice.review_target() {
            return Open::Review {
                task: target.task.to_owned(),
                wait: target.wait.map(str::to_owned),
            };
        }
        self.card
            .event
            .task
            .clone()
            .map_or(Open::Window, Open::Item)
    }

    /// Starts the press of `button`, which reads *Sending…* until it is answered.
    fn press(&mut self, button: Button, now: Instant) -> Vec<Effect> {
        let key = self.card.event.key.clone();
        let work = match button {
            Button::Undo => Work::Undo {
                key,
                step: self.card.step.clone(),
            },
            Button::Press(Action::AskLater) => Work::AskLater(key),
            Button::Press(action) => Work::Act(ActRequest {
                key,
                action,
                basis: self.card.event.content.basis.clone(),
                text: self.typed.clone().filter(|_| button.needs_text()),
            }),
        };
        self.pressed = Some(button);
        self.closing = self.id;
        let sending = Look {
            line: Some("Sending…".to_owned()),
            ..Look::default()
        };
        vec![
            self.draw(&sending, now),
            Effect::Press {
                entry: self.number,
                work,
            },
        ]
    }
}

impl Desk {
    /// Shows `event`, dressed with its buttons, in place of any notification of the same key.
    pub fn post(
        &mut self,
        event: PushEvent,
        capabilities: Capabilities,
        now: Instant,
    ) -> Vec<Effect> {
        let entry = self.take(event, capabilities);
        let fresh = Look {
            buttons: entry.card.offered(),
            ..Look::default()
        };
        vec![entry.draw(&fresh, now)]
    }

    /// Shows what a text sent from the reply window came to, as a press on the notification would.
    pub fn report(
        &mut self,
        event: PushEvent,
        capabilities: Capabilities,
        action: Action,
        answer: &crate::push_action::Answer,
        setting: Setting,
        now: Instant,
    ) -> Vec<Effect> {
        let entry = self.take(event, capabilities);
        entry.pressed = Some(Button::Press(action));
        let number = entry.number;
        self.answered(number, answer, setting, now)
    }

    /// Holds `event` as a new entry, in place of any of the same key.
    fn take(&mut self, event: PushEvent, capabilities: Capabilities) -> &mut Entry {
        let replaced = self
            .entries
            .iter()
            .position(|entry| entry.card.event.key == event.key)
            .map(|at| self.entries.remove(at))
            .and_then(|entry| entry.id);
        if self.entries.len() >= HELD {
            self.entries.remove(0);
        }
        self.next += 1;
        self.entries.push(Entry {
            number: self.next,
            card: Card { event, step: None },
            capabilities,
            id: replaced,
            drawn: Vec::new(),
            retry: None,
            typed: None,
            pressed: None,
            goes_at: None,
            holds: false,
            closing: None,
        });
        let last = self.entries.len() - 1;
        &mut self.entries[last]
    }

    /// The service showed the desk's notification `entry` as `id`.
    pub fn shown(&mut self, entry: u64, id: u32) {
        if let Some(found) = self.entry(entry) {
            found.id = Some(id);
        }
    }

    /// The service could not show `entry`: it is forgotten.
    pub fn not_shown(&mut self, entry: u64) {
        self.entries.retain(|each| each.number != entry);
    }

    /// The action `key` of the service's notification `id` was run.
    pub fn invoked(&mut self, id: u32, key: &str, now: Instant) -> Vec<Effect> {
        let Some(entry) = self.by_id(id) else {
            return Vec::new();
        };
        if key == DEFAULT_KEY {
            return vec![Effect::Open(entry.open())];
        }
        let drawn = entry.drawn.iter().copied();
        let Some(button) = drawn.into_iter().find(|button| key_of(*button) == key) else {
            return Vec::new();
        };
        if entry.pressed.is_some() {
            return Vec::new();
        }
        if let (true, Button::Press(action)) = (entry.asks_text(button, entry.retry), button) {
            // The window takes the notification's place until it is sent or closed. The entry is
            // kept, and the close is not the user's dismissal.
            entry.closing = entry.id;
            let mut effects: Vec<Effect> = entry.id.map(Effect::Close).into_iter().collect();
            effects.push(Effect::Compose {
                event: entry.card.event.clone(),
                action,
            });
            return effects;
        }
        entry.press(button, now)
    }

    /// `text` was typed into the inline reply of the service's notification `id`.
    pub fn replied(&mut self, id: u32, text: &str, now: Instant) -> Vec<Effect> {
        let Some(entry) = self.by_id(id) else {
            return Vec::new();
        };
        let asking = entry.drawn.iter().copied().find(|each| each.needs_text());
        let (Some(button), None) = (asking, entry.pressed) else {
            return Vec::new();
        };
        let text = text.trim();
        if text.is_empty() {
            entry.closing = entry.id;
            let look = look::nothing_typed(&entry.card);
            return vec![entry.draw(&look, now)];
        }
        entry.typed = Some(text.to_owned());
        entry.press(button, now)
    }

    /// The service closed its notification `id`.
    pub fn closed(&mut self, id: u32) {
        if let Some(entry) = self
            .entries
            .iter_mut()
            .find(|each| each.closing == Some(id))
        {
            entry.closing = None;
            return;
        }
        self.entries.retain(|each| each.id != Some(id));
    }

    /// What `key` tells of is closed or dealt with: its notification goes, unless it is showing what a press on it
    /// came to, or is waiting for that.
    pub fn withdraw(&mut self, key: &str) -> Vec<Effect> {
        let mut effects = Vec::new();
        self.entries.retain(|entry| {
            let goes = entry.card.event.key == key && entry.pressed.is_none() && !entry.holds;
            if goes {
                effects.extend(entry.id.map(Effect::Close));
            }
            !goes
        });
        effects
    }

    /// The press on `entry` was answered. One dismissed meanwhile shows nothing.
    pub fn answered(
        &mut self,
        entry: u64,
        answer: &crate::push_action::Answer,
        setting: Setting,
        now: Instant,
    ) -> Vec<Effect> {
        let Some(entry) = self.entry(entry) else {
            return Vec::new();
        };
        let Some(pressed) = entry.pressed.take() else {
            return Vec::new();
        };
        if !look::keeps_text(answer) {
            entry.typed = None;
        }
        let mut look = look::answered(&mut entry.card, pressed, answer, setting);
        // A text nobody took stays on the screen until it is read.
        if entry.typed.is_some() {
            look.goes_after = None;
        }
        vec![entry.draw(&look, now)]
    }

    /// Takes down what has stayed its time. The entry is kept until the service says it closed,
    /// so a press that raced the timer still counts.
    pub fn expire(&mut self, now: Instant) -> Vec<Effect> {
        let due = self
            .entries
            .iter_mut()
            .filter(|entry| entry.goes_at.is_some_and(|at| at <= now));
        due.filter_map(|entry| {
            entry.goes_at = None;
            entry.id.map(Effect::Close)
        })
        .collect()
    }

    /// How long until [`Self::expire`] has something to do.
    pub fn next_expiry(&self, now: Instant) -> Option<Duration> {
        self.entries
            .iter()
            .filter_map(|entry| entry.goes_at)
            .min()
            .map(|at| at.saturating_duration_since(now))
    }

    /// Takes down every notification with buttons, as the app quits and nothing would hear them.
    pub fn quit(&mut self) -> Vec<Effect> {
        let pressable = self
            .entries
            .drain(..)
            .filter(|entry| entry.capabilities.actions);
        pressable
            .filter_map(|entry| entry.id.map(Effect::Close))
            .collect()
    }

    /// The service was replaced: its ids are gone, and a new one's would be other programs'.
    pub fn forget(&mut self) {
        self.entries.clear();
    }

    fn entry(&mut self, number: u64) -> Option<&mut Entry> {
        self.entries.iter_mut().find(|entry| entry.number == number)
    }

    fn by_id(&mut self, id: u32) -> Option<&mut Entry> {
        self.entries.iter_mut().find(|entry| entry.id == Some(id))
    }
}
