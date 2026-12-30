//! Every row of the spec's *What each button writes*.

use super::*;
use Action::{Approve, AskLater, Broken, Done, Kept, Reply, RequestChanges, Skip, Start};

fn todo() -> TaskState {
    TaskState {
        status: Status::Ordinary(TaskStatus::Todo),
        compound: false,
        sub_items: SubItems::default(),
        blocked: false,
        has_spec: false,
        occurrence: false,
    }
}

fn agentic(status: AgenticStatus) -> TaskState {
    TaskState {
        status: Status::Agentic(status),
        has_spec: true,
        ..todo()
    }
}

fn overdue(task: TaskState) -> Vec<Action> {
    offer(&Subject::Overdue(task)).actions
}

fn why(task: TaskState, action: Action) -> Option<ActionRefusal> {
    refusal(&Subject::Overdue(task), action)
}

#[test]
fn each_kind_offers_its_buttons_in_order() {
    let occurrence = TaskState {
        occurrence: true,
        ..todo()
    };
    assert_eq!(overdue(todo()), [Done, Start]);
    assert_eq!(
        offer(&Subject::Generated(occurrence)).actions,
        [Done, Start, Skip]
    );
    assert_eq!(
        offer(&Subject::Commitment(Verdict::Unresolved)).actions,
        [Kept, Broken, AskLater]
    );
    assert_eq!(offer(&Subject::Review).actions, [Approve, RequestChanges]);
    assert_eq!(offer(&Subject::Question).actions, [Reply]);
    let locked = Subject::Capacity(vec![HandLock::Account("work".into())]);
    assert_eq!(offer(&locked).actions, [Action::Unlock]);
}

#[test]
fn done_is_not_offered_where_the_app_would_refuse_it() {
    let open = TaskState {
        sub_items: SubItems {
            open: 1,
            ..SubItems::default()
        },
        ..todo()
    };
    let compound = TaskState {
        compound: true,
        ..todo()
    };
    let blocked = TaskState {
        blocked: true,
        ..todo()
    };
    let done = TaskState {
        status: Status::Ordinary(TaskStatus::Done),
        ..todo()
    };
    assert_eq!(why(open, Done), Some(ActionRefusal::OpenSubItems));
    assert_eq!(why(compound, Done), Some(ActionRefusal::Compound));
    assert_eq!(why(blocked, Done), Some(ActionRefusal::Blocked));
    assert_eq!(why(done, Done), Some(ActionRefusal::AlreadyDone));
}

#[test]
fn start_begins_from_to_do_or_started_and_never_takes_an_agents_task() {
    let paused = TaskState {
        status: Status::Ordinary(TaskStatus::Started),
        ..todo()
    };
    let begun = TaskState {
        status: Status::Ordinary(TaskStatus::InProgress),
        ..todo()
    };
    let unspecified = TaskState {
        has_spec: false,
        ..agentic(AgenticStatus::Todo)
    };
    let blocked = TaskState {
        blocked: true,
        ..todo()
    };
    assert_eq!(why(paused, Start), None);
    assert_eq!(why(agentic(AgenticStatus::Todo), Start), None);
    assert_eq!(why(begun, Start), Some(ActionRefusal::AlreadyBegun));
    assert_eq!(why(blocked, Start), Some(ActionRefusal::Blocked));
    assert_eq!(why(unspecified, Start), Some(ActionRefusal::NoSpec));
    for held in [AgenticStatus::OnAgent, AgenticStatus::Review] {
        assert_eq!(why(agentic(held), Start), Some(ActionRefusal::HeldByAgent));
    }
}

#[test]
fn skip_is_offered_on_a_habit_occurrence_and_not_on_a_check() {
    assert_eq!(
        refusal(&Subject::Generated(todo()), Skip),
        Some(ActionRefusal::NotAnOccurrence)
    );
}

#[test]
fn unlock_is_offered_only_over_a_hand_lock() {
    assert!(offer(&Subject::Capacity(Vec::new())).actions.is_empty());
}

#[test]
fn the_basis_follows_what_the_buttons_write_and_names_nobody() {
    let begun = TaskState {
        status: Status::Ordinary(TaskStatus::InProgress),
        ..todo()
    };
    let first = basis(&Subject::Overdue(todo())).unwrap();
    assert_eq!(basis(&Subject::Overdue(todo())), Some(first.clone()));
    assert_ne!(basis(&Subject::Overdue(begun)), Some(first));
    let lock = |labels: &[&str]| {
        let locks = labels
            .iter()
            .map(|label| HandLock::Account((*label).to_owned()))
            .collect();
        basis(&Subject::Capacity(locks)).unwrap()
    };
    assert_eq!(lock(&["work", "home"]), lock(&["home", "work"]));
    assert_ne!(lock(&["work"]), lock(&["home"]));
    assert!(!lock(&["work"]).contains("work"));
    assert_eq!(basis(&Subject::Question), None);
}
