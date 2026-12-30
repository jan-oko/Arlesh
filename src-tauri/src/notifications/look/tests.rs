//! What a notification reads after a press.

use arlesh_core::push::model::{Channel, Content};

use super::*;

const STAYS: Duration = Duration::from_secs(3);
const SERVER: Setting = Setting {
    stays: STAYS,
    local: false,
};

fn card(actions: &[Action]) -> Card {
    Card {
        event: PushEvent {
            key: "overdue:1".into(),
            value: String::new(),
            channel: Channel::TaskOverdue,
            task: Some("task-1".into()),
            title: Some("Fix it".into()),
            content: Content {
                actions: actions.to_vec(),
                basis: Some("before".into()),
                ..Content::default()
            },
        },
        step: None,
    }
}

fn done(note: Option<ActNote>, step: Option<&str>) -> Answer {
    Answer::Answered(ActOutcome::Done {
        note,
        step: step.map(str::to_owned),
    })
}

const DONE: Button = Button::Press(Action::Done);
const START: Button = Button::Press(Action::Start);

#[test]
fn a_written_press_reads_what_happened_with_undo_for_the_set_time() {
    let mut card = card(&[Action::Done]);

    let look = answered(&mut card, DONE, &done(None, Some("g1")), SERVER);

    assert_eq!(look.line.as_deref(), Some("Done"));
    assert_eq!(look.buttons, [Button::Undo]);
    assert_eq!(look.goes_after, Some(STAYS));
    assert_eq!(card.step.as_deref(), Some("g1"));
}

#[test]
fn a_repeat_has_no_undo() {
    let already = Answer::Answered(ActOutcome::Already { note: None });

    let look = answered(&mut card(&[]), DONE, &already, SERVER);

    assert!(look.buttons.is_empty());
    assert_eq!(look.goes_after, Some(STAYS));
}

#[test]
fn an_unsent_staged_answer_keeps_the_result_on_screen() {
    let note = ActNote::StagedNotSent {
        text: "older".into(),
    };

    let look = answered(&mut card(&[]), DONE, &done(Some(note), Some("g1")), SERVER);

    assert_eq!(look.unsent.as_deref(), Some("older"));
    assert_eq!(look.goes_after, None);
}

#[test]
fn ask_later_names_the_time_and_is_undone_without_a_step() {
    let note = ActNote::Reminder {
        at: "2026-12-30T23:05:00".into(),
    };
    let mut card = card(&[Action::AskLater]);

    let look = answered(
        &mut card,
        Button::Press(Action::AskLater),
        &done(Some(note), None),
        SERVER,
    );

    assert_eq!(look.line.as_deref(), Some("I'll ask again at 23:05"));
    assert_eq!(look.buttons, [Button::Undo]);
    assert_eq!(card.step, None);
}

#[test]
fn a_notice_of_why_nothing_was_written_stays_ten_seconds() {
    let gone = Answer::Answered(ActOutcome::Gone {
        now: Gone::Answered,
    });

    let look = answered(&mut card(&[Action::Done]), DONE, &gone, SERVER);

    assert_eq!(look.line.as_deref(), Some("Already answered"));
    assert_eq!(look.goes_after, Some(GONE_STAYS));
    assert!(look.buttons.is_empty());
}

#[test]
fn a_changed_board_redraws_with_the_title_and_buttons_it_now_has() {
    let changed = Answer::Answered(ActOutcome::Changed {
        title: Some("Renamed".into()),
        offer: Offer {
            actions: vec![Action::Start],
            basis: Some("after".into()),
        },
    });
    let mut card = card(&[Action::Done]);

    let look = answered(&mut card, DONE, &changed, SERVER);

    assert_eq!(look.buttons, [START]);
    assert_eq!(card.event.title.as_deref(), Some("Renamed"));
    assert_eq!(card.event.content.basis.as_deref(), Some("after"));
}

#[test]
fn a_press_that_did_not_arrive_offers_try_again_first_and_stays() {
    let mut card = card(&[Action::Done, Action::Start]);

    let look = answered(
        &mut card,
        START,
        &Answer::Failed(Failure::NotReached),
        SERVER,
    );

    assert_eq!(look.buttons, [START, DONE]);
    assert_eq!(look.retry, Some(START));
    assert_eq!(look.goes_after, None);
}

#[test]
fn a_local_failure_speaks_of_no_server() {
    let local = Setting {
        local: true,
        ..SERVER
    };

    let look = answered(
        &mut card(&[Action::Done]),
        DONE,
        &Answer::Failed(Failure::Failed),
        local,
    );

    assert_eq!(
        look.line.as_deref(),
        Some("Not done: Arlesh could not save it")
    );
}

#[test]
fn an_undone_press_is_the_notification_as_it_arrived() {
    let mut card = card(&[Action::Done, Action::Start]);
    card.step = Some("g1".into());

    let look = answered(
        &mut card,
        Button::Undo,
        &Answer::Took(UndoOutcome::Undone),
        SERVER,
    );

    assert_eq!(look.line.as_deref(), Some("Undone"));
    assert_eq!(look.buttons, [DONE, START]);
    assert_eq!(look.goes_after, None);
}

#[test]
fn an_undo_of_a_changed_board_says_so_and_goes() {
    let look = answered(
        &mut card(&[Action::Done]),
        Button::Undo,
        &Answer::Took(UndoOutcome::Stale),
        SERVER,
    );

    assert_eq!(
        look.line.as_deref(),
        Some("Not undone: it has changed since")
    );
    assert_eq!(look.goes_after, Some(GONE_STAYS));
}
