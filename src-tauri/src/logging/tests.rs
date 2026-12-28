use super::*;

#[test]
fn the_press_timing_log_is_on_without_rust_log() {
    assert!(filter().to_string().contains(PRESS_LOG));
}
