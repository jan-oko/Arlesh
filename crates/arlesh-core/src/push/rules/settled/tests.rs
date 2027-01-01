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
    for (key, channel) in [
        (key("commitment"), Channel::CommitmentDue),
        ("capacity".to_owned(), Channel::CapacityLocked),
    ] {
        assert_eq!(withdrawal(&key, false).unwrap().channel, channel);
    }
    assert!(is_reviewed(&key("commitment")) && is_reviewed(&key("overdue")));
    assert!(!is_reviewed(&key("question")) && !is_reviewed("capacity"));
}

#[test]
fn a_commitment_is_closed_by_a_verdict_archiving_or_deletion() {
    use crate::push::rules::commitments::tests::{at, board, commitment, day};

    let now = at(30, 12, 0);
    let stands = |day_of: u32, archival, verdict| {
        let load = board(commitment(Some(day(day_of))), archival, verdict);
        commitment_on(&load, &load.commitments[0].id, now)
    };

    assert_eq!(
        stands(29, Archival::Live, Verdict::Unresolved),
        (true, Standing::Open)
    );
    assert_eq!(
        stands(29, Archival::Live, Verdict::Kept),
        (true, Standing::Closed)
    );
    assert_eq!(
        stands(29, Archival::Archived, Verdict::Unresolved),
        (true, Standing::Closed)
    );
    assert_eq!(
        stands(30, Archival::Live, Verdict::Unresolved),
        (false, Standing::Open)
    );
    assert_eq!(
        commitment_standing(None, None, None, now),
        (false, Standing::Closed)
    );
}

#[test]
fn ask_later_stands_until_a_verdict_and_a_moved_window_drops_it() {
    let later = "later:2026-12-30T13:00:00";

    assert_eq!(review(later, true, Standing::Open), Review::Keep);
    assert_eq!(review(later, false, Standing::Open), Review::Mark(LAPSED));
    assert_eq!(
        review(later, true, Standing::Closed),
        Review::Withdraw { keep: true }
    );
    assert_eq!(
        review(LAPSED, true, Standing::Closed),
        Review::Withdraw { keep: true }
    );
}

#[test]
fn overdue_news_goes_when_its_fact_ends_and_new_task_news_stays() {
    for value in [TOLD, BEGUN, LAPSED, LAPSED_BEGUN] {
        for standing in [Standing::Open, Standing::Begun] {
            assert_eq!(
                review_task(TaskNews::Overdue, value, false, standing),
                Review::Withdraw { keep: false }
            );
        }
    }
    assert_eq!(
        review_task(TaskNews::Overdue, SETTLED, false, Standing::Open),
        Review::Forget
    );
    assert_eq!(
        review_task(TaskNews::Generated, TOLD, false, Standing::Open),
        Review::Mark(LAPSED)
    );
}

#[test]
fn a_covered_new_task_is_never_withdrawn_or_forgotten_until_it_ends_closed() {
    let news = TaskNews::Generated;
    for standing in [Standing::Open, Standing::Begun, Standing::Closed] {
        assert_eq!(review_task(news, COVERED, true, standing), Review::Keep);
    }
    assert_eq!(
        review_task(news, COVERED, false, Standing::Open),
        Review::Keep
    );
    assert_eq!(
        review_task(news, COVERED, false, Standing::Closed),
        Review::Forget
    );
}
