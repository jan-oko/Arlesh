//! What is drawn, closed and sent as things happen to the notifications on screen.

use arlesh_core::push::model::{ActOutcome, Content as Dressing, UndoOutcome};

use super::*;
use crate::push_action::{Answer, Failure};

const PLASMA: Capabilities = Capabilities {
    actions: true,
    inline_reply: true,
    markup: false,
    quickshell: false,
};
const PLAIN: Capabilities = Capabilities {
    actions: true,
    inline_reply: false,
    markup: false,
    quickshell: false,
};
const STAYS: Duration = Duration::from_secs(3);
const SETTING: Setting = Setting {
    stays: STAYS,
    local: false,
};

fn event(key: &str, channel: Channel, actions: &[Action]) -> PushEvent {
    PushEvent {
        key: key.into(),
        value: String::new(),
        channel,
        task: Some("task-1".into()),
        title: Some("Fix it".into()),
        content: Dressing {
            actions: actions.to_vec(),
            basis: Some("basis".into()),
            ..Dressing::default()
        },
    }
}

fn overdue() -> PushEvent {
    event(
        "overdue:1",
        Channel::TaskOverdue,
        &[Action::Done, Action::Start],
    )
}

fn review() -> PushEvent {
    event(
        "question:w",
        Channel::AgentQuestion,
        &[Action::Approve, Action::RequestChanges],
    )
}

/// The one notification the effects show: its entry, what it replaces and its content.
fn shows(effects: &[Effect]) -> (u64, u32, &Content) {
    match effects.first() {
        Some(Effect::Notify {
            entry,
            replaces,
            content,
        }) => (*entry, *replaces, content),
        other => panic!("expected a notification, got {other:?}"),
    }
}

fn keys(content: &Content) -> Vec<&str> {
    content
        .actions
        .iter()
        .map(|(key, _)| key.as_str())
        .collect()
}

fn labels(content: &Content) -> Vec<&str> {
    content
        .actions
        .iter()
        .map(|(_, label)| label.as_str())
        .collect()
}

fn work(effects: &[Effect]) -> (u64, Work) {
    effects
        .iter()
        .find_map(|effect| match effect {
            Effect::Press { entry, work } => Some((*entry, work.clone())),
            _ => None,
        })
        .unwrap_or_else(|| panic!("expected a press, got {effects:?}"))
}

/// A desk showing `event` as the service's notification 7.
fn showing(event: PushEvent, capabilities: Capabilities) -> Desk {
    let mut desk = Desk::default();
    let effects = desk.post(event, capabilities, Instant::now());
    let (entry, _, _) = shows(&effects);
    desk.shown(entry, 7);
    desk
}

fn written(step: &str) -> Answer {
    Answer::Answered(ActOutcome::Done {
        note: None,
        step: Some(step.into()),
    })
}

#[test]
fn a_notification_carries_open_and_then_the_offered_buttons() {
    let effects = Desk::default().post(overdue(), PLAIN, Instant::now());

    let (_, replaces, content) = shows(&effects);
    assert_eq!(replaces, 0);
    assert_eq!(keys(content), ["default", "arlesh-done", "arlesh-start"]);
    assert_eq!(content.body, "Overdue: Fix it");
}

#[test]
fn a_service_with_no_actions_gets_none() {
    let effects = Desk::default().post(overdue(), Capabilities::default(), Instant::now());

    assert!(shows(&effects).2.actions.is_empty());
}

#[test]
fn a_notice_with_nothing_to_press_has_no_open_unless_it_is_an_agents() {
    let cleared = event("capacity", Channel::CapacityCleared, &[]);
    let cut = event("question:w", Channel::AgentQuestion, &[]);

    let cleared = Desk::default().post(cleared, PLAIN, Instant::now());
    let cut = Desk::default().post(cut, PLAIN, Instant::now());

    assert!(shows(&cleared).2.actions.is_empty());
    assert_eq!(keys(shows(&cut).2), ["default"]);
}

#[test]
fn markup_is_escaped_where_the_service_reads_it() {
    let mut event = overdue();
    event.title = Some("<b> & co".into());
    let markup = Capabilities {
        markup: true,
        ..PLAIN
    };

    let effects = Desk::default().post(event, markup, Instant::now());

    assert_eq!(shows(&effects).2.body, "Overdue: &lt;b&gt; &amp; co");
}

#[test]
fn a_service_with_inline_replies_takes_the_note_in_the_notification() {
    let effects = Desk::default().post(review(), PLASMA, Instant::now());

    let content = shows(&effects).2;
    assert_eq!(keys(content), ["default", "arlesh-approve", "inline-reply"]);
    assert_eq!(content.reply_hint, Some("What should change?"));
}

#[test]
fn without_inline_replies_request_changes_asks_for_the_reply_window_in_the_notifications_place() {
    let mut desk = showing(review(), PLAIN);
    let effects = desk.invoked(7, "arlesh-request_changes", Instant::now());

    assert_eq!(
        effects,
        [
            Effect::Close(7),
            Effect::Compose {
                event: review(),
                action: Action::RequestChanges
            }
        ]
    );
    // The close that follows is not the user's: the notification is still held, to be replaced.
    desk.closed(7);
    let back = desk.post(review(), PLAIN, Instant::now());
    assert_eq!(shows(&back).1, 7);
}

#[test]
fn what_the_reply_window_sent_is_shown_as_a_press_with_its_undo() {
    let mut desk = Desk::default();

    let effects = desk.report(
        review(),
        PLAIN,
        Action::RequestChanges,
        &written("g1"),
        SETTING,
        Instant::now(),
    );

    let content = shows(&effects).2;
    assert!(content.body.starts_with("Changes requested"));
    assert_eq!(keys(content), ["default", "arlesh-undo"]);
}

#[test]
fn quickshell_is_not_taken_at_its_word_about_inline_replies() {
    let listed: Vec<String> = ["actions", "inline-reply"].map(String::from).into();

    assert!(!Capabilities::of(&listed, "quickshell").inline_reply);
    assert!(Capabilities::of(&listed, "Plasma").inline_reply);
}

#[test]
fn an_approval_is_labelled_approve_and_merge_for_a_pull_request() {
    let mut event = review();
    event.content.merges = true;

    let effects = Desk::default().post(event, PLASMA, Instant::now());

    assert_eq!(labels(shows(&effects).2)[1], "Approve and merge");
}

#[test]
fn a_press_reads_sending_and_is_sent_once_with_its_basis() {
    let mut desk = showing(overdue(), PLAIN);

    let effects = desk.invoked(7, "arlesh-done", Instant::now());
    let again = desk.invoked(7, "arlesh-done", Instant::now());

    let (_, replaces, content) = shows(&effects);
    assert_eq!(replaces, 7);
    assert_eq!(content.body, "Sending…\nOverdue: Fix it");
    assert!(content.actions.is_empty());
    assert_eq!(
        work(&effects).1,
        Work::Act(ActRequest {
            key: "overdue:1".into(),
            action: Action::Done,
            basis: Some("basis".into()),
            text: None,
        })
    );
    assert!(again.is_empty());
}

#[test]
fn a_result_is_drawn_in_place_goes_after_its_time_and_still_takes_undo() {
    let mut desk = showing(overdue(), PLAIN);
    let start = Instant::now();
    let (entry, _) = work(&desk.invoked(7, "arlesh-done", start));
    desk.shown(entry, 8);
    desk.closed(7);

    let effects = desk.answered(entry, &written("g1"), SETTING, start);

    assert_eq!(shows(&effects).1, 8);
    assert_eq!(keys(shows(&effects).2), ["default", "arlesh-undo"]);
    assert_eq!(desk.next_expiry(start), Some(STAYS));
    assert_eq!(desk.expire(start + STAYS), [Effect::Close(8)]);
    // The click was already on its way when the timer took it down.
    let undo = desk.invoked(8, "arlesh-undo", start + STAYS);
    assert_eq!(
        work(&undo).1,
        Work::Undo {
            key: "overdue:1".into(),
            step: Some("g1".into())
        }
    );
}

#[test]
fn an_undone_press_brings_the_buttons_back_and_stays() {
    let mut desk = showing(overdue(), PLAIN);
    let now = Instant::now();
    let (entry, _) = work(&desk.invoked(7, "arlesh-done", now));
    desk.answered(entry, &written("g1"), SETTING, now);
    desk.invoked(7, "arlesh-undo", now);

    let effects = desk.answered(entry, &Answer::Took(UndoOutcome::Undone), SETTING, now);

    assert_eq!(
        keys(shows(&effects).2),
        ["default", "arlesh-done", "arlesh-start"]
    );
    assert_eq!(desk.next_expiry(now), None);
}

#[test]
fn a_typed_text_nobody_took_is_shown_and_sent_again_unchanged() {
    let mut desk = showing(review(), PLASMA);
    let now = Instant::now();
    let (entry, first) = work(&desk.replied(7, "  redo the tests ", now));

    let failed = desk.answered(entry, &Answer::Failed(Failure::NotReached), SETTING, now);
    let content = shows(&failed).2;
    assert!(content.body.contains("You wrote: redo the tests"));
    assert_eq!(
        content.actions[1],
        ("arlesh-request_changes".into(), "Try again".into())
    );

    let (_, second) = work(&desk.invoked(7, "arlesh-request_changes", now));
    assert_eq!(first, second);
}

#[test]
fn an_empty_reply_is_not_sent() {
    let mut desk = showing(review(), PLASMA);

    let effects = desk.replied(7, "   ", Instant::now());

    assert!(shows(&effects).2.body.starts_with("Nothing was typed"));
    assert_eq!(effects.len(), 1);
}

#[test]
fn a_dismissed_notification_is_forgotten() {
    let mut desk = showing(overdue(), PLAIN);

    desk.closed(7);

    assert!(desk.invoked(7, "arlesh-done", Instant::now()).is_empty());
}

#[test]
fn the_close_a_press_causes_is_not_a_dismissal_even_when_the_id_is_kept() {
    let mut desk = showing(overdue(), PLAIN);
    let now = Instant::now();
    let (entry, _) = work(&desk.invoked(7, "arlesh-done", now));
    desk.shown(entry, 7);
    desk.closed(7);

    let effects = desk.answered(entry, &written("g1"), SETTING, now);

    assert_eq!(shows(&effects).1, 7);
}

#[test]
fn each_of_several_notifications_takes_its_own_press() {
    let mut desk = showing(overdue(), PLAIN);
    let now = Instant::now();
    let other = desk.post(review(), PLAIN, now);
    desk.shown(shows(&other).0, 9);

    let (_, approve) = work(&desk.invoked(9, "arlesh-approve", now));
    let (_, done) = work(&desk.invoked(7, "arlesh-done", now));

    assert!(matches!(approve, Work::Act(act) if act.action == Action::Approve));
    assert!(matches!(done, Work::Act(act) if act.action == Action::Done));
}

#[test]
fn the_same_fact_shown_again_replaces_its_notification() {
    let mut desk = showing(overdue(), PLAIN);

    let effects = desk.post(overdue(), PLAIN, Instant::now());

    assert_eq!(shows(&effects).1, 7);
}

#[test]
fn another_programs_id_and_an_action_not_drawn_do_nothing() {
    let mut desk = showing(overdue(), PLAIN);
    let now = Instant::now();

    assert!(desk.invoked(99, "arlesh-done", now).is_empty());
    assert!(desk.invoked(7, "arlesh-approve", now).is_empty());
    assert!(desk.replied(99, "hello", now).is_empty());
}

#[test]
fn a_replaced_service_takes_its_ids_with_it() {
    let mut desk = showing(overdue(), PLAIN);

    desk.forget();

    assert!(desk.invoked(7, "arlesh-done", Instant::now()).is_empty());
}

#[test]
fn quitting_takes_down_what_could_still_be_pressed() {
    let mut desk = showing(overdue(), PLAIN);

    assert_eq!(desk.quit(), [Effect::Close(7)]);
}

#[test]
fn a_click_on_the_body_opens_the_item_and_presses_nothing() {
    let mut desk = showing(overdue(), PLAIN);

    let effects = desk.invoked(7, "default", Instant::now());

    assert_eq!(effects, [Effect::Open(Open::Item("task-1".into()))]);
}

#[test]
fn a_redrawn_review_asks_for_the_note_anew_rather_than_resending_the_old_one() {
    let mut desk = showing(review(), PLASMA);
    let now = Instant::now();
    let (entry, _) = work(&desk.replied(7, "first note", now));
    let changed = Answer::Answered(ActOutcome::Changed {
        title: None,
        offer: arlesh_core::push::model::Offer {
            actions: vec![Action::Approve, Action::RequestChanges],
            basis: None,
        },
    });

    let effects = desk.answered(entry, &changed, SETTING, now);

    let content = shows(&effects).2;
    assert_eq!(keys(content), ["default", "arlesh-approve", "inline-reply"]);
    assert!(content.body.contains("You wrote: first note"));
}

#[test]
fn the_count_of_missed_commitments_has_no_buttons_and_opens_the_window() {
    let count = PushEvent {
        key: "commitments-missed".into(),
        value: "3".into(),
        channel: Channel::CommitmentDue,
        task: None,
        title: None,
        content: Default::default(),
    };
    let mut desk = Desk::default();

    let effects = desk.post(count, PLASMA, Instant::now());

    let content = shows(&effects).2;
    assert_eq!(keys(content), ["default"]);
    assert!(content.body.starts_with("3 more commitments"));
}

#[test]
fn a_closed_wait_takes_its_notification_down() {
    let mut desk = showing(review(), PLASMA);

    assert!(desk.withdraw("question:other").is_empty());
    assert_eq!(desk.withdraw("question:w"), [Effect::Close(7)]);
    assert!(desk.withdraw("question:w").is_empty());
}

#[test]
fn a_result_on_show_and_a_press_under_way_are_not_taken_down_with_the_wait() {
    let mut desk = showing(review(), PLASMA);
    let now = Instant::now();
    let (entry, _) = work(&desk.invoked(7, "arlesh-approve", now));
    assert!(desk.withdraw("question:w").is_empty(), "sending");

    desk.answered(entry, &written("g1"), SETTING, now);

    assert!(desk.withdraw("question:w").is_empty(), "the result");
}
