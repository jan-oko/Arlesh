use super::*;

#[test]
fn what_is_missing_or_out_of_range_is_an_hour() {
    assert_eq!(minutes(None), 60);
    assert_eq!(minutes(Some(4)), 60);
    assert_eq!(minutes(Some(1441)), 60);
    assert_eq!(minutes(Some(-5)), 60);
}

#[test]
fn what_is_in_range_is_taken() {
    assert_eq!(minutes(Some(5)), 5);
    assert_eq!(minutes(Some(1440)), 1440);
}
