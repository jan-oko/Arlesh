use super::*;
use crate::tasks::model::{AgenticStatus, TaskStatus};

fn standing_of(status: Status) -> Standing {
    standing(Some((status, false)))
}

#[test]
fn in_progress_and_doing_are_begun_and_done_gone_or_archived_closed() {
    let begun = [
        Status::Ordinary(TaskStatus::InProgress),
        Status::Agentic(AgenticStatus::Doing),
    ];
    assert!(begun
        .into_iter()
        .all(|one| standing_of(one) == Standing::Begun));
    let open = [
        Status::Ordinary(TaskStatus::Todo),
        Status::Ordinary(TaskStatus::Started),
        Status::Agentic(AgenticStatus::OnAgent),
        Status::Agentic(AgenticStatus::Review),
    ];
    assert!(open
        .into_iter()
        .all(|one| standing_of(one) == Standing::Open));
    assert_eq!(
        standing_of(Status::Ordinary(TaskStatus::Done)),
        Standing::Closed
    );
    let todo = Status::Ordinary(TaskStatus::Todo);
    assert_eq!(standing(Some((todo, true))), Standing::Closed);
    assert_eq!(standing(None), Standing::Closed);
}

#[test]
fn beginning_it_withdraws_once_and_keeps_the_record_while_the_fact_holds() {
    assert_eq!(
        review(TOLD, true, Standing::Begun),
        Review::Withdraw { keep: true }
    );
    assert_eq!(review(SETTLED, true, Standing::Begun), Review::Keep);
    assert_eq!(review(SETTLED, true, Standing::Closed), Review::Keep);
}

#[test]
fn closing_it_withdraws_and_forgets_a_fact_that_ended() {
    assert_eq!(
        review(TOLD, false, Standing::Closed),
        Review::Withdraw { keep: false }
    );
    assert_eq!(review(SETTLED, false, Standing::Closed), Review::Forget);
}

#[test]
fn paused_it_is_armed_again_and_announces_nothing() {
    assert_eq!(review(SETTLED, true, Standing::Open), Review::Mark(TOLD));
    assert_eq!(review(BEGUN, true, Standing::Open), Review::Mark(TOLD));
    assert_eq!(review(TOLD, true, Standing::Open), Review::Keep);
}

#[test]
fn one_told_while_already_begun_stays() {
    assert_eq!(review(BEGUN, true, Standing::Begun), Review::Keep);
    assert_eq!(
        review(BEGUN, false, Standing::Closed),
        Review::Withdraw { keep: false }
    );
}

#[test]
fn a_fact_that_ended_unsettled_is_still_withdrawn_later_and_is_news_when_back() {
    assert_eq!(review(TOLD, false, Standing::Open), Review::Mark(LAPSED));
    assert_eq!(review(LAPSED, false, Standing::Open), Review::Keep);
    assert_eq!(
        review(LAPSED, false, Standing::Begun),
        Review::Withdraw { keep: false }
    );
    assert_eq!(
        review(BEGUN, false, Standing::Begun),
        Review::Mark(LAPSED_BEGUN)
    );
    assert_eq!(review(LAPSED_BEGUN, false, Standing::Begun), Review::Keep);
    assert_eq!(review(LAPSED, true, Standing::Open), Review::Keep);
    assert!(is_lapsed(LAPSED) && is_lapsed(LAPSED_BEGUN) && !is_lapsed(SETTLED));
}

#[test]
fn only_tasks_news_is_reviewed_and_each_withdrawal_names_its_channel() {
    let id = "01a2c924-0000-7000-8000-000000000004";
    let key = |kind: &str| format!("{kind}:{id}");
    assert!(is_task_news(&key("overdue")) && is_task_news(&key("generated")));
    assert!(!is_task_news(&key("progress")) && !is_task_news(&key("question")));
    for (kind, channel) in [
        ("question", Channel::AgentQuestion),
        ("overdue", Channel::TaskOverdue),
        ("generated", Channel::TaskGenerated),
        ("progress", Channel::TaskProgress),
    ] {
        let message = withdrawal(&key(kind), false).unwrap();
        assert_eq!(
            (message.channel, message.value.as_str()),
            (channel, WITHDRAWN)
        );
    }
    assert_eq!(withdrawal(&key("overdue"), true).unwrap().value, SETTLED);
    assert!(withdrawal(&key("commitment"), false).is_none());
    assert!(withdrawal("capacity", false).is_none());
}
