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
    ActNote, ActOutcome, Channel, DevicePlan, Gone, PushDevice, SentEntry, UndoOutcome,
    SUPPORTS_ACTIONS, SUPPORTS_COMMITMENT_DUE, SUPPORTS_KEY, SUPPORTS_TASK_PROGRESS,
    SUPPORTS_TASK_RESTORE, WITHDRAWN,
};
use rules::{commitments, key::FactKey, progress};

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
    let sent = db.push().sent(client).await?;
    let had_commitments = rules::message::supports(&sent, SUPPORTS_COMMITMENT_DUE);
    let had_restore = rules::message::supports(&sent, SUPPORTS_TASK_RESTORE);
    let new = db.push().register(client, fcm_token, &stamp).await?;
    db.push()
        .record(client, &[supports_entry(supports)], &stamp)
        .await?;
    let says = |what: &str| supports.iter().any(|one| one == what);
    // What it was sent before it recorded swipes may have been swiped away.
    if !had_restore && says(SUPPORTS_TASK_RESTORE) {
        db.push()
            .record(client, &progress::unheard(&sent), &stamp)
            .await?;
    }
    let gains_commitments = !had_commitments && says(SUPPORTS_COMMITMENT_DUE);
    if new || gains_commitments {
        let (load, at_capacity) = board_at_capacity(db, now).await?;
        if new {
            let baseline = rules::baseline(&rules::observe(&load, at_capacity));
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
        let plan = rules::plan(&facts, &commitments::still_told(&sent, now));
        // A notification to take down keeps its record until the push service has the message.
        let (withdraw, forget): (Vec<_>, Vec<_>) = plan
            .forget
            .into_iter()
            .partition(|key| mirrors && progress::is_progress(key));
        db.push().forget(&device.client, &forget).await?;
        let mut events = plan.send;
        if !origin.notifies() {
            // A Task in progress is a state the phone mirrors, whoever set it.
            let (still_owed, own): (Vec<_>, Vec<_>) = events.into_iter().partition(|event| {
                event.channel == Channel::TaskProgress
                    || looked_at.is_some_and(|since| {
                        commitments::made_by_time(event, &waiting, &sent, since)
                    })
            });
            db.push()
                .record(&device.client, &rules::told(&own), &now.to_string())
                .await?;
            events = still_owed;
        }
        events.extend(withdraw.iter().map(|key| progress::withdrawal(key)));
        if events.is_empty() {
            continue;
        }
        if rules::message::supports(&sent, SUPPORTS_ACTIONS) {
            for event in events.iter_mut().filter(|event| event.value != WITHDRAWN) {
                rules::message::dress(event, &load, &locks);
            }
        }
        plans.push(DevicePlan { device, events });
    }
    Ok(plans)
}

/// Records that `client` was told `entries`, the push service having accepted them. A withdrawal
/// leaves no record: the next time its fact holds is news.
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
    db.push().record(client, &told, sent_at).await
}

/// `client`'s phone lost notifications: it shows, or had swiped away, only the Tasks in progress
/// `kept` names. The record of every other one still in progress is forgotten, so the next look
/// sends it again as the board is then. Nothing for an app that did not say it records swipes.
#[tracing::instrument(skip(db, kept))]
pub async fn restore(
    db: &mut Db<Transactional>,
    client: &str,
    kept: &[String],
    now: NaiveDateTime,
) -> Result<(), AppError> {
    let sent = db.push().sent(client).await?;
    if !rules::message::supports(&sent, SUPPORTS_TASK_RESTORE) {
        return Ok(());
    }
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

/// **Ask later**: puts the Commitment `key` names off for `client`, an hour from `now`. It writes
/// the push record only, never the board, so it is no step of anyone's undo history.
#[tracing::instrument(skip(db))]
pub async fn remind(
    db: &mut Db<Transactional>,
    client: &str,
    key: &str,
    now: NaiveDateTime,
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
        let at = commitments::asks_again(now);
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
