use super::*;

fn at(text: &str) -> NaiveDateTime {
    NaiveDateTime::parse_from_str(text, "%Y-%m-%dT%H:%M:%S").expect("an instant")
}

#[test]
fn a_press_just_made_is_what_is_stamped() {
    let now = at("2026-12-29T10:00:05");
    for pressed in [
        "2026-12-29T09:59:55",
        "2026-12-29T10:00:05",
        "2026-12-29T10:00:07",
    ] {
        assert_eq!(stamped(Some(at(pressed)), now), at(pressed), "{pressed}");
    }
}

#[test]
fn an_old_or_future_time_is_not_taken() {
    let now = at("2026-12-29T10:00:05");
    for pressed in [
        "2026-12-29T09:59:54",
        "2026-12-29T10:00:08",
        "2020-01-01T00:00:00",
    ] {
        assert_eq!(stamped(Some(at(pressed)), now), now, "{pressed}");
    }
}

#[test]
fn a_time_never_moves_a_write_over_the_turn_of_the_day_or_a_part_of_day() {
    // The Arlesh Day turns at 02:00, and Parts of Day change on the hour.
    for (pressed, now) in [
        ("2026-12-29T01:59:59", "2026-12-29T02:00:01"),
        ("2026-12-29T11:59:59", "2026-12-29T12:00:01"),
        ("2026-12-29T12:00:01", "2026-12-29T11:59:59"),
    ] {
        assert_eq!(stamped(Some(at(pressed)), at(now)), at(now), "{pressed}");
    }
}

#[test]
fn a_write_with_no_time_of_its_own_is_stamped_now() {
    let now = at("2026-12-29T10:00:05");
    assert_eq!(stamped(None, now), now);
}
