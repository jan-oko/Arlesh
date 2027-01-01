//! Phone push notifications: which devices are registered, and what each has been told
//! (migration 0099). The rules live in [`rules`]; this module gathers what they need.
//!
//! The tables are the server's own, like `server_tokens`: the desktop app never reads them and
//! they are not journaled ([`crate::undo::EXCLUDED_TABLES`]). See `docs/spec/notifications.md`.

pub mod act;
pub mod model;
pub mod rules;

use chrono::NaiveDateTime;

use crate::{
    board::ChangeOrigin,
    database::session::{Db, Transactional},
    error::{AppError, WireError},
    mindmap::{self, model::MindmapLoad},
    tasks::model::Verdict,
};

use model::{
    is_withdrawal, ActNote, ActOutcome, Channel, DevicePlan, Gone, PushDevice, SentEntry,
    UndoOutcome, CAPACITY_KEY, SUPPORTS_ACTIONS, SUPPORTS_CLOSED_WITHDRAWAL,
    SUPPORTS_COMMITMENT_DUE, SUPPORTS_KEY, SUPPORTS_NEW_OR_OVERDUE, SUPPORTS_TASK_PROGRESS,
    WITHDRAWN,
};
use rules::{commitments, key::FactKey, news, progress, settled};

#[derive(sqlx::FromRow)]
struct DeviceRow {
    client: String,
    fcm_token: String,
}

impl From<DeviceRow> for PushDevice {
    fn from(row: DeviceRow) -> Self {
        Self {
            client: row.client,
            fcm_token: row.fcm_token,
        }
    }
}

#[derive(sqlx::FromRow)]
struct SentRow {
    key: String,
    value: String,
}

impl From<SentRow> for SentEntry {
    fn from(row: SentRow) -> Self {
        Self {
            key: row.key,
            value: row.value,
        }
    }
}

/// Reads and writes the registered devices and what they were told, on a session's connection.
///
/// Obtained as `db.push()`; see [`Db`](crate::database::session::Db) for the borrow rules.
pub struct PushOperator<'session> {
    /// The session's connection, borrowed for the duration of this operator's life.
    connection: &'session mut sqlx::SqliteConnection,
}

impl<'session> PushOperator<'session> {
    /// Wraps the connection a session is lending.
    pub(crate) fn new(connection: &'session mut sqlx::SqliteConnection) -> Self {
        Self { connection }
    }

    /// Registers `client`'s FCM token, replacing the one it had. Another device holding the same
    /// token is dropped: a token belongs to one device. Answers whether `client` is new.
    #[tracing::instrument(skip(self, fcm_token))]
    pub async fn register(
        &mut self,
        client: &str,
        fcm_token: &str,
        registered_at: &str,
    ) -> Result<bool, sqlx::Error> {
        let known: Option<String> =
            sqlx::query_scalar("SELECT client FROM push_devices WHERE client = ?")
                .bind(client)
                .fetch_optional(&mut *self.connection)
                .await?;
        let stale: Vec<String> = sqlx::query_scalar(
            "SELECT client FROM push_devices WHERE fcm_token = ? AND client != ?",
        )
        .bind(fcm_token)
        .bind(client)
        .fetch_all(&mut *self.connection)
        .await?;
        for other in stale {
            self.unregister(&other).await?;
        }
        sqlx::query(
            "INSERT INTO push_devices (client, fcm_token, registered_at) VALUES (?, ?, ?) \
             ON CONFLICT(client) DO UPDATE SET fcm_token = excluded.fcm_token",
        )
        .bind(client)
        .bind(fcm_token)
        .bind(registered_at)
        .execute(&mut *self.connection)
        .await?;
        Ok(known.is_none())
    }

    /// Removes `client`'s registration and its record of what it was told. Answers `false` when it
    /// had none.
    #[tracing::instrument(skip(self))]
    pub async fn unregister(&mut self, client: &str) -> Result<bool, sqlx::Error> {
        sqlx::query("DELETE FROM push_sent WHERE client = ?")
            .bind(client)
            .execute(&mut *self.connection)
            .await?;
        let removed = sqlx::query("DELETE FROM push_devices WHERE client = ?")
            .bind(client)
            .execute(&mut *self.connection)
            .await?
            .rows_affected();
        Ok(removed == 1)
    }

    /// Every registered device, by name.
    #[tracing::instrument(skip(self))]
    pub async fn devices(&mut self) -> Result<Vec<PushDevice>, sqlx::Error> {
        let rows: Vec<DeviceRow> =
            sqlx::query_as("SELECT client, fcm_token FROM push_devices ORDER BY client")
                .fetch_all(&mut *self.connection)
                .await?;
        Ok(rows.into_iter().map(Into::into).collect())
    }

    /// What `client` has been told.
    #[tracing::instrument(skip(self))]
    pub async fn sent(&mut self, client: &str) -> Result<Vec<SentEntry>, sqlx::Error> {
        let rows: Vec<SentRow> =
            sqlx::query_as("SELECT key, value FROM push_sent WHERE client = ? ORDER BY key")
                .bind(client)
                .fetch_all(&mut *self.connection)
                .await?;
        Ok(rows.into_iter().map(Into::into).collect())
    }

    /// Records that `client` was told `entries`, replacing what a key held.
    #[tracing::instrument(skip(self, entries))]
    pub async fn record(
        &mut self,
        client: &str,
        entries: &[SentEntry],
        sent_at: &str,
    ) -> Result<(), sqlx::Error> {
        for entry in entries {
            sqlx::query(
                "INSERT INTO push_sent (client, key, value, sent_at) VALUES (?, ?, ?, ?) \
                 ON CONFLICT(client, key) DO UPDATE SET value = excluded.value, \
                 sent_at = excluded.sent_at",
            )
            .bind(client)
            .bind(&entry.key)
            .bind(&entry.value)
            .bind(sent_at)
            .execute(&mut *self.connection)
            .await?;
        }
        Ok(())
    }

    /// Forgets that `client` was told `keys`.
    #[tracing::instrument(skip(self, keys))]
    pub async fn forget(&mut self, client: &str, keys: &[String]) -> Result<(), sqlx::Error> {
        for key in keys {
            sqlx::query("DELETE FROM push_sent WHERE client = ? AND key = ?")
                .bind(client)
                .bind(key)
                .execute(&mut *self.connection)
                .await?;
        }
        Ok(())
    }
}

/// The board at `now`, with the Agentic Tasks of the agents at capacity blocked, and whether any
/// agent is at capacity: the one fact a device is told about capacity.
async fn board_at_capacity(
    db: &mut Db<Transactional>,
    now: NaiveDateTime,
) -> Result<(MindmapLoad, bool), AppError> {
    let blocking = crate::agents::service::blocking(db, now).await?;
    let at_capacity = !blocking.is_none();
    Ok((mindmap::board(db, now, blocking).await?, at_capacity))
}

/// The reserved record of what `client`'s app supports, as it last registered.
fn supports_entry(supports: &[String]) -> SentEntry {
    SentEntry {
        key: SUPPORTS_KEY.to_owned(),
        value: supports.join(","),
    }
}

/// Registers `client` for push, and answers whether it was new. `supports` is what its app
/// understands, replaced on every registration: left out, the device is sent what an app without
/// buttons reads. A new device is taken to have been
/// told everything true on the board at `now`, so it hears only of what happens after it
/// registers, as is one that newly supports Commitments of those already waiting; a known one (a token rotated, the app restarted) keeps its record, and so is still
/// owed what happened while it was away.
#[tracing::instrument(skip(db, fcm_token))]
pub async fn register_device(
    db: &mut Db<Transactional>,
    client: &str,
    fcm_token: &str,
    supports: &[String],
    now: NaiveDateTime,
) -> Result<bool, AppError> {
    let stamp = now.to_string();
    let had_commitments =
        rules::message::supports(&db.push().sent(client).await?, SUPPORTS_COMMITMENT_DUE);
    let new = db.push().register(client, fcm_token, &stamp).await?;
    db.push()
        .record(client, &[supports_entry(supports)], &stamp)
        .await?;
    let gains_commitments =
        !had_commitments && supports.iter().any(|one| one == SUPPORTS_COMMITMENT_DUE);
    if new || gains_commitments {
        let (load, at_capacity) = board_at_capacity(db, now).await?;
        if new {
            let mut observed = rules::observe(&load, at_capacity);
            if supports.iter().any(|one| one == SUPPORTS_CLOSED_WITHDRAWAL) {
                settled::mark_begun(&mut observed.facts, &load);
            }
            let baseline = rules::baseline(&observed);
            db.push().record(client, &baseline, &stamp).await?;
        }
        if gains_commitments {
            let waiting: Vec<_> = commitments::waiting(&load, now)
                .into_iter()
                .map(|one| one.event)
                .collect();
            db.push()
                .record(client, &rules::told(&waiting), &stamp)
                .await?;
        }
    }
    Ok(new)
}

/// What every registered device is to be sent now, from one derivation of the board at `now`.
/// What a device was told that no longer holds is forgotten here; what is sent is recorded by the
/// caller, with [`PushOperator::record`], once the push service has accepted it.
///
/// `origin` is who caused what happened since the last look. The user's own changes are sent to
/// nobody: what they made true is recorded as told here and then, so it is not owed at a later
/// look either. A Commitment that came due since `looked_at`, the last look, is sent all the
/// same: time asked for it, not the user.
#[tracing::instrument(skip(db))]
pub async fn plan_all(
    db: &mut Db<Transactional>,
    now: NaiveDateTime,
    origin: ChangeOrigin,
    looked_at: Option<NaiveDateTime>,
) -> Result<Vec<DevicePlan>, AppError> {
    let devices = db.push().devices().await?;
    if devices.is_empty() {
        return Ok(Vec::new());
    }
    let (load, at_capacity) = board_at_capacity(db, now).await?;
    let observed = rules::observe(&load, at_capacity);
    let locks = if observed.capacity_locked {
        act::hand_locks(&crate::agents::service::capacity_hold(db, now).await?)
    } else {
        Vec::new()
    };
    let waiting = commitments::waiting(&load, now);
    let working = progress::in_progress(&load);
    let mut plans = Vec::new();
    for device in devices {
        let sent = db.push().sent(&device.client).await?;
        let mut facts = observed.clone();
        if rules::message::supports(&sent, SUPPORTS_COMMITMENT_DUE) {
            facts
                .facts
                .extend(waiting.iter().map(|one| one.event.clone()));
        }
        let mirrors = rules::message::supports(&sent, SUPPORTS_TASK_PROGRESS);
        if mirrors {
            facts.facts.extend(working.iter().cloned());
        }
        let closes = rules::message::supports(&sent, SUPPORTS_CLOSED_WITHDRAWAL);
        let mut told = commitments::still_told(&sent, now);
        if closes {
            settled::mark_begun(&mut facts.facts, &load);
            told.retain(|entry| !settled::is_lapsed(&entry.value));
        }
        let plan = rules::plan(&facts, &told);
        // A notification to take down keeps its record until the push service has the message.
        let mut withdraw = Vec::new();
        let mut forget = Vec::new();
        for key in plan.forget {
            match FactKey::parse(&key) {
                _ if closes && settled::is_reviewed(&key) => {}
                _ if mirrors && progress::is_progress(&key) => {
                    withdraw.extend(settled::withdrawal(&key, false));
                }
                Some(FactKey::Question(_)) if closes => {
                    withdraw.extend(settled::withdrawal(&key, false));
                }
                _ => forget.push(key),
            }
        }
        let mut events = plan.send;
        if rules::message::supports(&sent, SUPPORTS_NEW_OR_OVERDUE) {
            news::fold(&mut events);
        }
        if closes {
            let mut reviewed = review_records(&load, &facts, &sent, now);
            if !facts.capacity_locked && cleared_in_silence(&sent, origin) {
                // Not the news that it is clear, which would be news of the user's own act.
                events.retain(|event| event.key != CAPACITY_KEY);
                reviewed.mark.push(SentEntry {
                    key: CAPACITY_KEY.to_owned(),
                    value: settled::WITHDRAWING.to_owned(),
                });
                reviewed
                    .withdraw
                    .extend(settled::withdrawal(CAPACITY_KEY, false));
            }
            withdraw.extend(reviewed.withdraw);
            forget.extend(reviewed.forget);
            db.push()
                .record(&device.client, &reviewed.mark, &now.to_string())
                .await?;
        }
        db.push().forget(&device.client, &forget).await?;
        if !origin.notifies() {
            // A Task in progress is a state the phone mirrors, whoever set it.
            let (still_owed, own): (Vec<_>, Vec<_>) = events.into_iter().partition(|event| {
                event.channel == Channel::TaskProgress
                    || looked_at.is_some_and(|since| {
                        commitments::made_by_time(event, &waiting, &sent, since)
                    })
            });
            db.push()
                .record(
                    &device.client,
                    &news::unfold(rules::told(&own)),
                    &now.to_string(),
                )
                .await?;
            events = still_owed;
        }
        events.extend(withdraw);
        if events.is_empty() {
            continue;
        }
        if rules::message::supports(&sent, SUPPORTS_ACTIONS) {
            for event in events
                .iter_mut()
                .filter(|event| !is_withdrawal(&event.value))
            {
                rules::message::dress(event, &load, &locks);
            }
        }
        plans.push(DevicePlan { device, events });
    }
    Ok(plans)
}

/// Whether the lock `sent` says the device shows was cleared with nothing to say of it: by the
/// user's own write, now or at a look whose withdrawal was not taken.
fn cleared_in_silence(sent: &[SentEntry], origin: ChangeOrigin) -> bool {
    sent.iter()
        .filter(|entry| entry.key == CAPACITY_KEY)
        .any(|entry| {
            entry.value == settled::WITHDRAWING
                || (entry.value == rules::LOCKED && !origin.notifies())
        })
}

/// What a look does with a device's records that say how they stand.
#[derive(Default)]
struct Reviewed {
    mark: Vec<SentEntry>,
    forget: Vec<String>,
    withdraw: Vec<crate::push::model::PushEvent>,
}

/// Each record of a Task's news or a Commitment's question in `sent`, against the board.
fn review_records(
    load: &MindmapLoad,
    facts: &model::Observed,
    sent: &[SentEntry],
    now: NaiveDateTime,
) -> Reviewed {
    let mut reviewed = Reviewed::default();
    for entry in sent.iter().filter(|entry| settled::is_reviewed(&entry.key)) {
        let review = match FactKey::parse(&entry.key) {
            Some(FactKey::Commitment(id)) => {
                let (ended, standing) = settled::commitment_on(load, &id, now);
                settled::review(&entry.value, ended, standing)
            }
            Some(FactKey::Task(id, news)) => settled::review_task(
                news,
                &entry.value,
                facts.facts.iter().any(|fact| fact.key == entry.key),
                settled::standing_on(load, &id),
            ),
            _ => continue,
        };
        match review {
            settled::Review::Keep => {}
            settled::Review::Mark(value) => reviewed.mark.push(SentEntry {
                key: entry.key.clone(),
                value: value.to_owned(),
            }),
            settled::Review::Forget => reviewed.forget.push(entry.key.clone()),
            settled::Review::Withdraw { keep } => {
                reviewed
                    .withdraw
                    .extend(settled::withdrawal(&entry.key, keep));
            }
        }
    }
    reviewed
}

/// Records that `client` was told `entries`, the push service having accepted them. A withdrawal
/// leaves no record: the next time its fact holds is news. One of a fact that still holds is
/// recorded as settled.
#[tracing::instrument(skip(db, entries))]
pub async fn record(
    db: &mut Db<Transactional>,
    client: &str,
    entries: &[SentEntry],
    sent_at: &str,
) -> Result<(), sqlx::Error> {
    let (withdrawn, told): (Vec<_>, Vec<_>) = entries
        .iter()
        .cloned()
        .partition(|entry| entry.value == WITHDRAWN);
    let keys: Vec<String> = withdrawn.into_iter().map(|entry| entry.key).collect();
    db.push().forget(client, &keys).await?;
    db.push()
        .record(client, &news::unfold(told), sent_at)
        .await
}

/// `client`'s phone is missing notifications: it shows, or has snoozed, only the Tasks in
/// progress `kept` names. The record of every other one still in progress is forgotten, so the
/// next look sends it again as the board is then.
#[tracing::instrument(skip(db, kept))]
pub async fn restore(
    db: &mut Db<Transactional>,
    client: &str,
    kept: &[String],
    now: NaiveDateTime,
) -> Result<(), AppError> {
    let sent = db.push().sent(client).await?;
    let (load, _) = board_at_capacity(db, now).await?;
    let lost = progress::lost(&sent, &progress::in_progress(&load), kept);
    db.push().forget(client, &lost).await?;
    Ok(())
}

impl From<crate::undo::Reversal> for UndoOutcome {
    fn from(reversal: crate::undo::Reversal) -> Self {
        match reversal {
            crate::undo::Reversal::Undone => Self::Undone,
            crate::undo::Reversal::AlreadyUndone => Self::Already,
            crate::undo::Reversal::Stale => Self::Stale,
        }
    }
}

/// **Undo** of **Ask later**: the Commitment `key` names counts as told again, so no reminder
/// comes.
#[tracing::instrument(skip(db))]
pub async fn cancel_reminder(
    db: &mut Db<Transactional>,
    client: &str,
    key: &str,
    now: NaiveDateTime,
) -> Result<UndoOutcome, sqlx::Error> {
    let sent = db.push().sent(client).await?;
    let Some(entry) = sent.into_iter().find(|entry| entry.key == key) else {
        return Ok(UndoOutcome::Stale);
    };
    if !commitments::is_put_off(&entry.value) {
        return Ok(UndoOutcome::Already);
    }
    let told = SentEntry {
        value: String::new(),
        ..entry
    };
    db.push().record(client, &[told], &now.to_string()).await?;
    Ok(UndoOutcome::Undone)
}

/// **Ask later**: puts the Commitment `key` names off for `client`, from `now` for the `minutes`
/// its snooze time says ([`rules::snooze::minutes`]). It writes
/// the push record only, never the board, so it is no step of anyone's undo history.
#[tracing::instrument(skip(db))]
pub async fn remind(
    db: &mut Db<Transactional>,
    client: &str,
    key: &str,
    now: NaiveDateTime,
    minutes: Option<i64>,
) -> Result<ActOutcome, WireError> {
    let Some(FactKey::Commitment(id)) = FactKey::parse(key) else {
        return Err(WireError::invalid_request(
            "only a Commitment can be asked about later",
        ));
    };
    let (load, _) = board_at_capacity(db, now)
        .await
        .map_err(WireError::from_error)?;
    if commitments::waiting(&load, now)
        .iter()
        .any(|one| one.event.key == key)
    {
        let at = commitments::asks_again(now, minutes);
        let entry = SentEntry {
            key: key.to_owned(),
            value: commitments::put_off(at),
        };
        db.push()
            .record(client, &[entry], &now.to_string())
            .await
            .map_err(WireError::from_error)?;
        return Ok(ActOutcome::Done {
            note: Some(ActNote::Reminder {
                at: at.format("%Y-%m-%dT%H:%M:%S").to_string(),
            }),
            step: None,
        });
    }
    let judged = load
        .commitments
        .iter()
        .find(|commitment| commitment.id == id)
        .map(|commitment| commitment.verdict)
        .filter(|verdict| *verdict != Verdict::Unresolved);
    Ok(ActOutcome::Gone {
        now: match judged {
            Some(verdict) => Gone::Judged { verdict },
            None => Gone::NotThere,
        },
    })
}

#[cfg(test)]
mod tests;
