use super::*;

fn at(text: &str) -> NaiveDateTime {
    NaiveDateTime::parse_from_str(text, "%Y-%m-%dT%H:%M:%S").unwrap()
}

fn idle(last_seen: &str) -> Standing {
    Standing {
        holds_claim: false,
        child_holds_claim: false,
        last_seen: at(last_seen),
    }
}

#[test]
fn a_claimless_agent_is_a_leftover_after_seven_days() {
    let seen = "2026-11-01T10:00:00";

    assert!(!expired(idle(seen), at("2026-11-08T09:59:59")));
    assert!(expired(idle(seen), at("2026-11-08T10:00:00")));
}

#[test]
fn an_agent_holding_a_claim_is_never_a_leftover() {
    let agent = Standing {
        holds_claim: true,
        ..idle("2026-01-01T00:00:00")
    };

    assert!(!expired(agent, at("2026-11-08T10:00:00")));
}

#[test]
fn an_agent_with_a_child_holding_a_claim_is_kept() {
    let agent = Standing {
        child_holds_claim: true,
        ..idle("2026-01-01T00:00:00")
    };

    assert!(!expired(agent, at("2026-11-08T10:00:00")));
}

#[test]
fn activity_is_written_when_never_noted_or_half_an_hour_old() {
    let noted = at("2026-11-08T10:00:00");

    assert!(activity_due(None, noted));
    assert!(!activity_due(Some(noted), at("2026-11-08T10:29:59")));
    assert!(activity_due(Some(noted), at("2026-11-08T10:30:00")));
}
