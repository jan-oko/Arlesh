use super::*;
use crate::nodes::id::tid;

fn content(name: &str, setup: &str) -> SavedTabContent {
    SavedTabContent {
        name: name.to_string(),
        place: None,
        setup: setup.to_string(),
    }
}

fn placed(kind: &str, id: &str) -> SavedTabContent {
    SavedTabContent {
        place: Some(SavedTabPlace {
            kind: kind.to_string(),
            id: id.to_string(),
        }),
        ..content("Today", "{}")
    }
}

#[test]
fn a_blank_name_is_refused_and_one_at_the_limit_is_not() {
    assert_eq!(
        check_content(&content(" \t ", "{}")),
        Err(SavedTabRefusal::BlankName)
    );
    let longest = "é".repeat(MAX_NAME_CHARS);
    assert_eq!(check_content(&content(&longest, "{}")), Ok(()));
    assert_eq!(
        check_content(&content(&format!("{longest}é"), "{}")),
        Err(SavedTabRefusal::NameTooLong)
    );
}

#[test]
fn a_place_has_both_parts_or_is_not_there() {
    assert_eq!(check_content(&placed("task", "x")), Ok(()));
    for half in [placed("task", ""), placed("", "x")] {
        assert_eq!(check_content(&half), Err(SavedTabRefusal::HalfAPlace));
    }
}

#[test]
fn a_setup_is_a_json_object_of_a_bounded_size() {
    for not_an_object in ["", "[]", "3", "null", "{"] {
        assert_eq!(
            check_content(&content("Today", not_an_object)),
            Err(SavedTabRefusal::SetupNotAnObject),
            "{not_an_object:?}"
        );
    }
    let big = format!("{{\"a\":\"{}\"}}", "x".repeat(MAX_SETUP_BYTES));
    assert_eq!(
        check_content(&content("Today", &big)),
        Err(SavedTabRefusal::SetupTooLarge)
    );
}

#[test]
fn an_expected_content_must_still_hold_in_full() {
    let stored = content("Today", "{\"a\":1}");

    assert_eq!(check_expected(&stored, None), Ok(()));
    assert_eq!(check_expected(&stored, Some(&stored)), Ok(()));
    for other in [
        content("Tomorrow", "{\"a\":1}"),
        content("Today", "{\"a\": 1}"),
        placed("task", "x"),
    ] {
        assert_eq!(
            check_expected(&stored, Some(&other)),
            Err(SavedTabRefusal::ChangedSince)
        );
    }
}

#[test]
fn a_move_places_the_row_by_the_neighbours_that_are_still_there() {
    let order = [tid(1), tid(2), tid(3), tid(4)];
    let moving = |after: Option<i64>, before: Option<i64>| {
        moved(&order, tid(3), after.map(tid), before.map(tid))
    };

    assert_eq!(moving(Some(1), Some(2)), [tid(1), tid(3), tid(2), tid(4)]);
    // To either end.
    assert_eq!(moving(None, Some(1)), [tid(3), tid(1), tid(2), tid(4)]);
    assert_eq!(moving(Some(4), None), [tid(1), tid(2), tid(4), tid(3)]);
    // The neighbour after which it was dropped is gone: the other one places it.
    assert_eq!(moving(Some(9), Some(2)), [tid(1), tid(3), tid(2), tid(4)]);
    // Both gone, or itself: last.
    assert_eq!(moving(Some(8), Some(9)), [tid(1), tid(2), tid(4), tid(3)]);
    assert_eq!(moving(Some(3), Some(3)), [tid(1), tid(2), tid(4), tid(3)]);
}

#[test]
fn only_the_positions_that_change_are_rewritten() {
    let current = [(tid(1), 0), (tid(2), 1), (tid(3), 2)];

    assert_eq!(
        repositioned(&current, &[tid(1), tid(3), tid(2)]),
        [(tid(3), 1), (tid(2), 2)]
    );
    assert_eq!(repositioned(&current, &[tid(1), tid(2), tid(3)]), []);
}

#[test]
fn a_new_row_goes_after_the_largest_position() {
    assert_eq!(next_position(&[]), 0);
    assert_eq!(next_position(&[(tid(1), 0), (tid(2), 7)]), 8);
}

#[test]
fn a_restored_position_that_is_taken_moves_the_rows_from_there_down() {
    let current = [(tid(1), 0), (tid(2), 1), (tid(3), 4)];

    assert_eq!(restored_at(&current, 1), [(tid(2), 2), (tid(3), 5)]);
    // Free: nothing moves.
    assert_eq!(restored_at(&current, 2), []);
    assert_eq!(restored_at(&current, 9), []);
}
