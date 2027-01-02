//! Minting the id of a row about to be created.
//!
//! A new row's id is a UUIDv7 (ADR 0017, decision 9): time-ordered, so rows made together sort
//! together, and random enough that two devices never pick the same. A caller that already has an id
//! (a client creating a row it has shown) sends it; every other path asks here.
//!
//! A write that creates rows its caller never names (a copy, a Flow start, a fork) mints them here
//! too. A client that predicts such a write and sends it to the server would otherwise end with
//! different ids on each side. So a write may run **under a seed**: while one is set, the ids this
//! module mints are a function of the seed and of how many were minted before, so two databases that
//! run the same code over the same rows under the same seed mint the same ids. The client sends the
//! seed as the `X-Arlesh-Request-Id` header, and the server runs the call under it.
//!
//! The seed is a UUIDv7, so it also says **when** the write was pressed: what the write stamps and
//! the positions it gives come from that ([`write_instant`], [`insertion_position`]), within the
//! bounds of [`write_time`](super::rules::write_time), so the two runs agree on those too.

use std::collections::HashMap;
use std::future::Future;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use chrono::{DateTime, NaiveDateTime, Utc};

use sha2::{Digest, Sha256};
use uuid::Uuid;

use super::{id::RowId, rules::write_time};

/// The seed a write runs under, and how many ids it has minted so far.
struct Seed {
    id: RowId,
    minted: AtomicU32,
    positioned: AtomicU32,
    /// How many copies each original has had under this seed.
    copied: Mutex<HashMap<RowId, u32>>,
}

tokio::task_local! {
    static SEED: Seed;
}

/// A fresh UUIDv7, or the next id of the seed this write runs under.
pub fn new_row_id() -> RowId {
    SEED.try_with(Seed::next_id)
        .unwrap_or_else(|_| Uuid::now_v7())
        .hyphenated()
}

/// The id of a copy of the node `original`. Under a seed it is a function of the two alone, not of
/// what else the write minted, so whoever knows the seed can tell it before the copy is made
/// ([`copy_id_under`]): a pasted copy is shown ahead of its write by that. A second copy of one
/// original under one seed gets another id. Without a seed, a fresh UUIDv7.
pub fn copy_id(original: RowId) -> RowId {
    SEED.try_with(|seed| {
        let mut copied = seed
            .copied
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let earlier = copied.entry(original).or_insert(0);
        let id = seeded_copy_id(seed.id, original, *earlier);
        *earlier += 1;
        id
    })
    .unwrap_or_else(|_| Uuid::now_v7().hyphenated())
}

/// The id [`copy_id`] gives the first copy of `original` made by a write running under `seed`.
pub fn copy_id_under(seed: RowId, original: RowId) -> RowId {
    seeded_copy_id(seed, original, 0)
}

fn seeded_copy_id(seed: RowId, original: RowId, earlier: u32) -> RowId {
    let digest = Sha256::new()
        .chain_update(seed.as_uuid().as_bytes())
        .chain_update(b"copy")
        .chain_update(original.as_uuid().as_bytes())
        .chain_update(earlier.to_be_bytes());
    stamped_like(seed, &digest.finalize()).hyphenated()
}

/// A UUIDv7 with `seed`'s millisecond timestamp and `digest`'s first bytes as its random bits.
fn stamped_like(seed: RowId, digest: &[u8]) -> Uuid {
    let mut random = [0u8; 10];
    random.copy_from_slice(&digest[..10]);
    // The seed's top 48 bits are a UUIDv7's millisecond timestamp; any other seed has bits there too.
    let milliseconds = (seed.as_uuid().as_u128() >> 80) as u64;
    uuid::Builder::from_unix_timestamp_millis(milliseconds, &random).into_uuid()
}

/// Runs `work` with every id it mints a function of `seed`.
///
/// The seed lasts for the task `work` runs on: a task it spawns mints at random.
pub async fn with_seed<F: Future>(seed: RowId, work: F) -> F::Output {
    SEED.scope(
        Seed {
            id: seed,
            minted: AtomicU32::new(0),
            positioned: AtomicU32::new(0),
            copied: Mutex::default(),
        },
        work,
    )
    .await
}

/// The seed the current write runs under, for the caller that must tell another process.
pub fn current_seed() -> Option<RowId> {
    SEED.try_with(|seed| seed.id).ok()
}

/// The wall-clock instant the current write is stamped with, when the reader's clock says `now`:
/// the moment it was pressed, when it runs under a seed that says so within bounds, else `now`.
pub fn write_instant(now: NaiveDateTime) -> NaiveDateTime {
    write_time::stamped(SEED.try_with(Seed::pressed_at).ok().flatten(), now)
}

/// The millisecond timestamp a freshly inserted row takes as its sort position: the moment of the
/// press, and one more for each row after the first, when the write runs under an accepted seed.
pub fn insertion_position() -> i64 {
    SEED.try_with(Seed::next_position)
        .ok()
        .flatten()
        .unwrap_or_else(|| {
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis() as i64
        })
}

impl Seed {
    /// The instant the seed was minted, in the host's wall clock. `None` for a seed that carries
    /// no time.
    fn pressed_at(&self) -> Option<NaiveDateTime> {
        let instant = DateTime::<Utc>::from_timestamp_millis(self.milliseconds()?)?;
        Some(crate::clock::wall_clock_at(
            instant,
            crate::clock::time_zone(),
        ))
    }

    fn milliseconds(&self) -> Option<i64> {
        let (seconds, nanos) = self.id.as_uuid().get_timestamp()?.to_unix();
        i64::try_from(seconds)
            .ok()?
            .checked_mul(1000)?
            .checked_add(i64::from(nanos / 1_000_000))
    }

    fn next_position(&self) -> Option<i64> {
        let pressed = self.pressed_at()?;
        if write_time::stamped(Some(pressed), crate::clock::now()) != pressed {
            return None;
        }
        let later = self.positioned.fetch_add(1, Ordering::Relaxed);
        Some(self.milliseconds()? + i64::from(later))
    }

    /// The UUIDv7 with this seed's millisecond timestamp and random bits hashed from the seed and
    /// the count of ids minted before this one.
    fn next_id(&self) -> Uuid {
        let count = self.minted.fetch_add(1, Ordering::Relaxed);
        let digest = Sha256::new()
            .chain_update(self.id.as_uuid().as_bytes())
            .chain_update(count.to_be_bytes())
            .finalize();
        stamped_like(self.id, &digest)
    }
}

#[cfg(test)]
mod tests;
