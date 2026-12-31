use super::*;

fn command(program: &'static str, arguments: &'static [&'static str]) -> Dms {
    Dms {
        program,
        arguments,
        within: Duration::from_millis(200),
    }
}

#[test]
fn the_menu_is_closed_with_fixed_arguments_and_a_second_to_answer() {
    let dms = Dms::default();

    assert_eq!(dms.program, "dms");
    assert_eq!(dms.arguments, ["ipc", "call", "notifications", "close"]);
    assert_eq!(dms.within, Duration::from_secs(1));
}

#[test]
fn a_command_missing_failing_or_slow_is_an_error_in_bounded_time() {
    assert!(command("true", &[]).close().is_ok());
    assert!(matches!(
        command("arlesh-no-such-command", &[]).close(),
        Err(MenuError::NotRun(_))
    ));
    assert!(matches!(
        command("false", &[]).close(),
        Err(MenuError::Failed(_))
    ));

    let began = Instant::now();
    assert!(matches!(
        command("sleep", &["5"]).close(),
        Err(MenuError::Slow)
    ));
    assert!(began.elapsed() < Duration::from_secs(4));
}
