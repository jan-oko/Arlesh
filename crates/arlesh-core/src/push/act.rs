//! A press of a notification's button: one checked write.
//!
//! The checks run in a fixed order, the first that applies winning: what the button asks for
//! already holds; what it was about is gone; what it writes differs from the basis it was drawn
//! for; the rules refuse it now; otherwise it is written, through the writer the app's own gesture
//! uses. So a press sent twice never toggles anything, and a stale one writes nothing. See
//! `docs/adr/0022-notification-action-buttons.md`.

use chrono::NaiveDateTime;

use crate::{
    agents::{self, model::AgentAction, service::CapacityHold},
    database::session::{Db, SessionFactory, Transactional},
    error::{WireError, WireErrorKind},
    mindmap::{self, model::MindmapLoad},
    nodes::{composite, id::NodeId, write},
    tasks::model::{
        Commitment, Expectation, ExpectationArchival, ExpectationStatus, ReviewVerdict, Task,
        TaskArchival, UpdateCommitmentRequest, UpdateExpectationRequest, UpdateTaskRequest,
        Verdict,
    },
};

use super::{
    model::{ActNote, ActOutcome, ActRequest, Action, ActionRefusal, Gone, Offer, CAPACITY_KEY},
    rules::{
        actions::{self, HandLock, Subject},
        subject,
    },
};

#[cfg(test)]
mod tests;

/// Runs `request` in one transaction of `factory` at `now`, committing only what was written: a
/// writer's refusal leaves nothing behind and is answered as [`ActOutcome::Refused`].
#[tracing::instrument(skip(factory, request), fields(key = %request.key, action = request.action.as_str()))]
pub async fn press(
    factory: &SessionFactory,
    request: &ActRequest,
    now: NaiveDateTime,
) -> Result<ActOutcome, WireError> {
    let mut db = factory.begin().await.map_err(WireError::from_error)?;
    match act(&mut db, request, now).await? {
        Attempt::Keep(outcome) => {
            db.commit().await.map_err(WireError::from_error)?;
            Ok(outcome)
        }
        Attempt::RolledBack { refusal, offer } => {
            drop(db);
            Ok(ActOutcome::Refused {
                reason: ActionRefusal::Writer,
                message: Some(refusal.message().to_owned()),
                offer,
            })
        }
    }
}

/// What a press came to, and whether its transaction is to be kept.
enum Attempt {
    /// Commit: the outcome stands.
    Keep(ActOutcome),
    /// A writer refused partway: roll back.
    RolledBack { refusal: WireError, offer: Offer },
}

/// The fact a notification's tag names.
enum FactKey {
    Question(NodeId),
    Task(NodeId, TaskNews),
    Commitment(NodeId),
    Capacity,
}

/// Which of the two things a Task's notification told of it.
#[derive(Clone, Copy)]
enum TaskNews {
    Overdue,
    Generated,
}

fn parse_key(key: &str) -> Result<FactKey, WireError> {
    if key == CAPACITY_KEY {
        return Ok(FactKey::Capacity);
    }
    let unknown = || {
        WireError::new(
            WireErrorKind::InvalidRequest,
            "no notification has this key",
            None,
        )
    };
    let (kind, id) = key.split_once(':').ok_or_else(unknown)?;
    let id: NodeId = id.parse().map_err(|_| unknown())?;
    match kind {
        "question" => Ok(FactKey::Question(id)),
        "overdue" => Ok(FactKey::Task(id, TaskNews::Overdue)),
        "generated" => Ok(FactKey::Task(id, TaskNews::Generated)),
        "commitment" => Ok(FactKey::Commitment(id)),
        _ => Err(unknown()),
    }
}

async fn act(
    db: &mut Db<Transactional>,
    request: &ActRequest,
    now: NaiveDateTime,
) -> Result<Attempt, WireError> {
    let key = parse_key(&request.key)?;
    if matches!(key, FactKey::Capacity) {
        return unlock(db, request, now).await;
    }
    let blocking = agents::service::blocking(db, now)
        .await
        .map_err(WireError::from_error)?;
    let load = mindmap::board(db, now, blocking)
        .await
        .map_err(WireError::from_error)?;
    match key {
        FactKey::Task(id, news) => on_task(db, request, &load, &id, news, now).await,
        FactKey::Commitment(id) => on_commitment(db, request, &load, &id, now).await,
        FactKey::Question(id) => on_wait(db, request, &load, &id, now).await,
        FactKey::Capacity => unlock(db, request, now).await,
    }
}

fn kept(outcome: ActOutcome) -> Result<Attempt, WireError> {
    Ok(Attempt::Keep(outcome))
}

fn already() -> Result<Attempt, WireError> {
    kept(ActOutcome::Already { note: None })
}

fn gone(now: Gone) -> Result<Attempt, WireError> {
    kept(ActOutcome::Gone { now })
}

/// The checks every subject shares once it is known to be there: the basis, then the rules. `None`
/// when the write may go ahead.
fn check(request: &ActRequest, subject: &Subject, title: Option<&str>) -> Option<ActOutcome> {
    let offer = actions::offer(subject);
    if offer.basis != request.basis {
        return Some(ActOutcome::Changed {
            title: title.map(str::to_owned),
            offer,
        });
    }
    let reason = actions::refusal(subject, request.action)?;
    Some(ActOutcome::Refused {
        reason,
        message: None,
        offer,
    })
}

/// A writer's answer: done, or a refusal to roll back. A fault of ours is an error, which the
/// phone tries again.
fn written<T, E: Into<WireError>>(
    result: Result<T, E>,
    offer: Offer,
) -> Result<Attempt, WireError> {
    match result.map_err(Into::into) {
        Ok(_) => kept(ActOutcome::Done { note: None }),
        Err(error) if error.kind() == WireErrorKind::Internal => Err(error),
        Err(refusal) => Ok(Attempt::RolledBack { refusal, offer }),
    }
}

async fn on_task(
    db: &mut Db<Transactional>,
    request: &ActRequest,
    load: &MindmapLoad,
    id: &NodeId,
    news: TaskNews,
    now: NaiveDateTime,
) -> Result<Attempt, WireError> {
    let Some(task) = load.tasks.iter().find(|task| task.id == *id) else {
        return gone(Gone::NotThere);
    };
    let archived = task.archival == TaskArchival::Archived
        || subject::is_archived(&load.lifecycles, "task", id);
    if holds_already(request.action, task, archived) {
        return already();
    }
    if archived {
        return gone(Gone::NotThere);
    }
    let state = subject::task_state(load, task);
    let status = state.status;
    let subject = match news {
        TaskNews::Overdue => Subject::Overdue(state),
        TaskNews::Generated => Subject::Generated(state),
    };
    if let Some(outcome) = check(request, &subject, Some(&task.title)) {
        return kept(outcome);
    }
    let mut update = UpdateTaskRequest::default();
    match request.action {
        Action::Done => update.status = Some(actions::finished(status)),
        Action::Start => update.status = actions::started(status).ok(),
        // Skipping is deleting the occurrence, which archives it.
        Action::Skip => {
            let result = write::delete(db, "task", id, now).await;
            return written(
                result.map_err(WireError::from_error),
                actions::offer(&subject),
            );
        }
        _ => {
            return Err(WireError::internal(
                "the rules offered no write for this button",
            ))
        }
    }
    let result = composite::update_task_confirmed(db, id, update, false, None, now).await;
    written(result, actions::offer(&subject))
}

fn holds_already(action: Action, task: &Task, archived: bool) -> bool {
    match action {
        Action::Done => task.status.is_done(),
        Action::Start => actions::started(task.status) == Err(ActionRefusal::AlreadyBegun),
        Action::Skip => archived,
        _ => false,
    }
}

async fn on_commitment(
    db: &mut Db<Transactional>,
    request: &ActRequest,
    load: &MindmapLoad,
    id: &NodeId,
    now: NaiveDateTime,
) -> Result<Attempt, WireError> {
    let found: Option<&Commitment> = load.commitments.iter().find(|item| item.id == *id);
    let Some(commitment) = found else {
        return gone(Gone::NotThere);
    };
    let pressed = match request.action {
        Action::Kept => Some(Verdict::Kept),
        Action::Broken => Some(Verdict::Broken),
        _ => None,
    };
    if commitment.verdict != Verdict::Unresolved {
        return match pressed {
            Some(verdict) if verdict == commitment.verdict => already(),
            _ => gone(Gone::Judged {
                verdict: commitment.verdict,
            }),
        };
    }
    if subject::is_archived(&load.lifecycles, "commitment", id) {
        return gone(Gone::NotThere);
    }
    let subject = Subject::Commitment(commitment.verdict);
    if let Some(outcome) = check(request, &subject, Some(&commitment.title)) {
        return kept(outcome);
    }
    let Some(verdict) = pressed else {
        return Err(WireError::internal(
            "the rules offered no write for this button",
        ));
    };
    let update = UpdateCommitmentRequest {
        verdict: Some(verdict),
        ..UpdateCommitmentRequest::default()
    };
    let result = write::update_commitment(db, id, update, now).await;
    written(
        result.map_err(WireError::from_error),
        actions::offer(&subject),
    )
}

/// What a button on a question or a review releases it with.
fn release_of(request: &ActRequest) -> (Option<ReviewVerdict>, Option<String>) {
    let text = request
        .text
        .as_deref()
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(str::to_owned);
    match request.action {
        Action::Approve => (Some(ReviewVerdict::Approved), None),
        Action::RequestChanges => (Some(ReviewVerdict::ChangesRequested), text),
        _ => (None, text),
    }
}

/// Whether `wait` was released as this press would release it.
fn released_so(
    wait: &Expectation,
    action: Action,
    verdict: Option<ReviewVerdict>,
    text: Option<&str>,
) -> bool {
    let held = wait.review.as_ref().and_then(|review| review.verdict);
    let answered = wait.answer.as_deref().map(str::trim);
    match action {
        Action::Approve => held == verdict,
        Action::RequestChanges => held == verdict && answered == text,
        Action::Reply => wait.review.is_none() && answered == text,
        _ => false,
    }
}

async fn on_wait(
    db: &mut Db<Transactional>,
    request: &ActRequest,
    load: &MindmapLoad,
    id: &NodeId,
    now: NaiveDateTime,
) -> Result<Attempt, WireError> {
    let found = load.expectations.iter().find(|wait| wait.id == *id);
    let Some(wait) = found.filter(|wait| wait.agentic && wait.question) else {
        return gone(Gone::NotThere);
    };
    let (verdict, text) = release_of(request);
    if wait.status == ExpectationStatus::Released {
        return match released_so(wait, request.action, verdict, text.as_deref()) {
            true => already(),
            false => gone(Gone::Answered),
        };
    }
    let task = load.tasks.iter().find(|task| task.id == wait.parent_id);
    let put_away = wait.archival == ExpectationArchival::Archived
        || subject::is_archived(&load.lifecycles, "task", &wait.parent_id);
    if put_away {
        return gone(Gone::NotThere);
    }
    let subject = match wait.review {
        Some(_) => Subject::Review,
        None => Subject::Question,
    };
    if let Some(outcome) = check(request, &subject, task.map(|task| task.title.as_str())) {
        return kept(outcome);
    }
    let needs_text = matches!(request.action, Action::Reply | Action::RequestChanges);
    if needs_text && text.is_none() {
        return kept(ActOutcome::Refused {
            reason: ActionRefusal::EmptyText,
            message: None,
            offer: actions::offer(&subject),
        });
    }
    let update = UpdateExpectationRequest {
        status: Some(ExpectationStatus::Released),
        answer: text.map(Some),
        verdict,
        ..UpdateExpectationRequest::default()
    };
    let result = write::update_expectation(db, id, update, now).await;
    let attempt = written(
        result.map_err(WireError::from_error),
        actions::offer(&subject),
    )?;
    db.answer_drafts()
        .delete(id)
        .await
        .map_err(WireError::from_error)?;
    Ok(attempt)
}

fn hand_locks(hold: &CapacityHold) -> Vec<HandLock> {
    let agents = hold
        .locked_agents
        .iter()
        .map(|agent| HandLock::Agent(format!("{agent:?}")));
    let accounts = hold.locked_accounts.iter().cloned().map(HandLock::Account);
    agents.chain(accounts).collect()
}

fn usage_note(hold: &CapacityHold) -> Option<ActNote> {
    hold.usage_resets_at
        .clone()
        .map(|resets_at| ActNote::UsageLimit { resets_at })
}

async fn unlock(
    db: &mut Db<Transactional>,
    request: &ActRequest,
    now: NaiveDateTime,
) -> Result<Attempt, WireError> {
    let hold = agents::service::capacity_hold(db, now)
        .await
        .map_err(WireError::from_error)?;
    let locks = hand_locks(&hold);
    if request.action == Action::Unlock && locks.is_empty() {
        return kept(ActOutcome::Already {
            note: usage_note(&hold),
        });
    }
    if let Some(outcome) = check(request, &Subject::Capacity(locks), None) {
        return kept(outcome);
    }
    for agent in &hold.locked_agents {
        agents::service::act(db, *agent, AgentAction::Lock { locked: false })
            .await
            .map_err(WireError::from_error)?;
    }
    for account in &hold.locked_accounts {
        agents::service::set_account_locked(db, account, false)
            .await
            .map_err(WireError::from_error)?;
    }
    kept(ActOutcome::Done {
        note: usage_note(&hold),
    })
}
