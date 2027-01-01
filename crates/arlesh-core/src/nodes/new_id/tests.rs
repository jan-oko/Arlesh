use super::*;
use crate::nodes::id::parse_row_id;

async fn mint(seed: RowId, count: usize) -> Vec<RowId> {
    with_seed(seed, async { (0..count).map(|_| new_row_id()).collect() }).await
}

#[tokio::test]
async fn the_same_seed_mints_the_same_ids() {
    let seed = Uuid::now_v7().hyphenated();

    assert_eq!(mint(seed, 5).await, mint(seed, 5).await);
}

#[tokio::test]
async fn one_seed_mints_distinct_ids_and_another_seed_other_ids() {
    let ids = mint(Uuid::now_v7().hyphenated(), 5).await;

    let distinct: std::collections::HashSet<_> = ids.iter().collect();
    assert_eq!(distinct.len(), 5);
    assert_ne!(ids, mint(Uuid::now_v7().hyphenated(), 5).await);
}

#[tokio::test]
async fn a_seeded_id_is_a_valid_uuid_v7_stamped_with_the_seeds_time() {
    let seed = Uuid::now_v7().hyphenated();

    for id in mint(seed, 3).await {
        let parsed = parse_row_id(&id.to_string()).unwrap().into_uuid();
        assert_eq!(parsed.get_version_num(), 7);
        assert_eq!(parsed.get_timestamp(), seed.as_uuid().get_timestamp());
    }
}

#[tokio::test]
async fn without_a_seed_ids_are_random_and_no_seed_is_current() {
    assert_eq!(current_seed(), None);
    assert_ne!(new_row_id(), new_row_id());
}

#[tokio::test]
async fn the_current_seed_is_the_one_the_write_runs_under() {
    let seed = Uuid::now_v7().hyphenated();

    let seen = with_seed(seed, async { current_seed() }).await;

    assert_eq!(seen, Some(seed));
}

fn seed_made_at(instant: chrono::DateTime<chrono::Utc>) -> RowId {
    let milliseconds = u64::try_from(instant.timestamp_millis()).expect("after 1970");
    uuid::Builder::from_unix_timestamp_millis(milliseconds, &[7; 10])
        .into_uuid()
        .hyphenated()
}

#[tokio::test]
async fn a_write_is_stamped_with_the_moment_its_seed_was_made() {
    let seed = new_row_id();
    let made = seed
        .as_uuid()
        .get_timestamp()
        .and_then(|stamp| {
            let (seconds, nanos) = stamp.to_unix();
            chrono::DateTime::from_timestamp(i64::try_from(seconds).ok()?, nanos)
        })
        .expect("a UUIDv7");
    let pressed = crate::clock::wall_clock_at(made, crate::clock::time_zone());

    // The reader's clock a moment on, as the server's is when it takes the write.
    let now = pressed + chrono::TimeDelta::milliseconds(1);
    let stamped = with_seed(seed, async { write_instant(now) }).await;

    // Unless a Part of Day began in that millisecond.
    if stamped != now {
        assert_eq!(stamped, pressed);
    }
}

#[tokio::test]
async fn a_time_older_than_is_taken_on_trust_is_not_stamped() {
    let seed = seed_made_at(chrono::Utc::now() - chrono::TimeDelta::days(3));
    let now = crate::clock::now();

    let (stamped, position) =
        with_seed(seed, async { (write_instant(now), insertion_position()) }).await;

    assert_eq!(stamped, now);
    assert!(position >= now_milliseconds() - 60_000);
}

#[tokio::test]
async fn rows_one_write_places_keep_their_order_and_both_runs_place_them_alike() {
    let seed = new_row_id();
    let run = || with_seed(seed, async { [insertion_position(), insertion_position()] });

    let [first, second] = run().await;

    assert_eq!(second, first + 1);
    assert_eq!(run().await, [first, second]);
}

#[test]
fn an_unseeded_write_is_stamped_with_the_readers_own_clock() {
    let now = crate::clock::now();
    assert_eq!(write_instant(now), now);
}

fn now_milliseconds() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

#[tokio::test]
async fn a_copys_id_is_told_from_the_seed_and_the_original_alone() {
    let seed = Uuid::now_v7().hyphenated();
    let original = Uuid::now_v7().hyphenated();

    let minted = with_seed(seed, async {
        new_row_id();
        copy_id(original)
    })
    .await;

    assert_eq!(minted, copy_id_under(seed, original));
}

#[tokio::test]
async fn copies_differ_by_seed_by_original_and_when_one_original_is_copied_again() {
    let (seed, other) = (Uuid::now_v7().hyphenated(), Uuid::now_v7().hyphenated());
    let (a, b) = (Uuid::now_v7().hyphenated(), Uuid::now_v7().hyphenated());

    let (first, second) = with_seed(seed, async { (copy_id(a), copy_id(a)) }).await;

    assert_ne!(first, second);
    assert_ne!(first, copy_id_under(seed, b));
    assert_ne!(first, copy_id_under(other, a));
}

#[tokio::test]
async fn without_a_seed_a_copys_id_is_random() {
    let original = Uuid::now_v7().hyphenated();

    assert_ne!(copy_id(original), copy_id(original));
}
