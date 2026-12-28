//! The composite operations against a migrated in-memory board.
//!
//! The board:
//!
//! ```text
//! Growth (domain 1, opened to the MCP as a root)
//! ├── Arlesh (domain 2)
//! │   ├── Ship (goal 10)
//! │   │   └── Docs (task 100, Agentic)
//! │   └── Launch (goal 11)
//! │       └── Announce (task 101, Agentic)
//! └── Body (domain 3)
//! Elsewhere (domain 4, not opened)
//! ```

use super::*;
use crate::access::model::NodeTable;
use crate::database::session::{Db, Transactional};
use crate::nodes::id::tid;
use sqlx::{sqlite::SqlitePoolOptions, SqlitePool};

fn at(text: &str) -> NaiveDateTime {
    NaiveDateTime::parse_from_str(text, TIME_FORMAT).unwrap()
}

fn node(kind: NodeTable, id: i64) -> NodeKey {
    NodeKey::new(kind, tid(id))
}

struct Board {
    pool: SqlitePool,
    factory: SessionFactory,
}

async fn board() -> Board {
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect("sqlite::memory:")
        .await
        .unwrap();
    crate::database::run_migrations(&pool).await.unwrap();
    for sql in [
        "INSERT INTO domains (id, title, subtype) VALUES ('00000000-0000-7000-8000-000000000385', 'Growth', 'aspect')",
        "INSERT INTO domains (id, title, subtype, parent_id, status) VALUES ('00000000-0000-7000-8000-000000000386', 'Arlesh', 'project', '00000000-0000-7000-8000-000000000385', 'active')",
        "INSERT INTO domains (id, title, subtype, parent_id, status) VALUES ('00000000-0000-7000-8000-000000000387', 'Body', 'project', '00000000-0000-7000-8000-000000000385', 'active')",
        "INSERT INTO domains (id, title, subtype) VALUES ('00000000-0000-7000-8000-000000000388', 'Elsewhere', 'aspect')",
        "INSERT INTO goals (id, title, parent_type, parent_id, status) VALUES ('00000000-0000-7000-8000-00000000000a', 'Ship', 'domain', '00000000-0000-7000-8000-000000000386', 'active')",
        "INSERT INTO goals (id, title, parent_type, parent_id, status) VALUES ('00000000-0000-7000-8000-00000000000b', 'Launch', 'domain', '00000000-0000-7000-8000-000000000386', 'active')",
        "INSERT INTO tasks (id, title, parent_type, parent_id, status, agentic) VALUES ('00000000-0000-7000-8000-000000000064', 'Docs', 'goal', '00000000-0000-7000-8000-00000000000a', 'agentic_todo', 1)",
        "INSERT INTO tasks (id, title, parent_type, parent_id, status, agentic) VALUES ('00000000-0000-7000-8000-000000000065', 'Announce', 'goal', '00000000-0000-7000-8000-00000000000b', 'agentic_todo', 1)",
        "INSERT INTO mcp_roots (node_kind, node_id) VALUES ('domain', '00000000-0000-7000-8000-000000000385')",
    ] {
        sqlx::query(sql).execute(&pool).await.unwrap();
    }
    let factory = SessionFactory::new(pool.clone());
    Board { pool, factory }
}

impl Board {
    async fn db(&self) -> Db<Transactional> {
        self.factory.begin().await.unwrap()
    }

    async fn pin(&self, now: &str) -> String {
        let mut db = self.db().await;
        let issued = issue_pin(&mut db, at(now)).await.unwrap();
        db.commit().await.unwrap();
        issued.pin
    }

    async fn attach(&self, name: &str, account: &str, now: &str) -> Attached {
        self.attach_in(&format!("session-{name}"), name, account, now)
            .await
    }

    async fn attach_in(&self, session: &str, name: &str, account: &str, now: &str) -> Attached {
        let pin = self.pin(now).await;
        attach(
            &self.factory,
            at(now),
            AttachRequest {
                credential: Credential::Pin(pin),
                session_uuid: session.to_owned(),
                name: Some(name.to_owned()),
                account: Some(account.to_owned()),
            },
        )
        .await
        .unwrap()
    }

    async fn claim(&self, agent: AgentId, root: NodeKey, now: &str) -> Result<Agent, AgentError> {
        let mut db = self.db().await;
        let claimed = claim(&mut db, agent, root, at(now)).await?;
        db.commit().await.unwrap();
        Ok(claimed)
    }

    async fn act(&self, agent: AgentId, action: AgentAction) -> Result<(), AgentError> {
        let mut db = self.db().await;
        act(&mut db, agent, action).await?;
        db.commit().await.unwrap();
        Ok(())
    }

    async fn view(&self, agent: AgentId) -> AgentView {
        let mut db = self.db().await;
        view(&mut db, agent).await.unwrap().unwrap()
    }

    async fn blocking(&self, now: &str) -> Blocking {
        let mut db = self.db().await;
        blocking(&mut db, at(now)).await.unwrap()
    }

    async fn report(&self, agent: AgentId, kind: &str, percent: f64, resets: &str, now: &str) {
        let mut db = self.db().await;
        report_usage(
            &mut db,
            agent,
            &[UsageWindow {
                kind: kind.to_owned(),
                percent_used: percent,
                resets_at: resets.to_owned(),
            }],
            at(now),
        )
        .await
        .unwrap();
        db.commit().await.unwrap();
    }
}

const NOW: &str = "2026-11-07T10:00:00";

#[tokio::test]
async fn a_pin_makes_an_agent_with_a_token_and_is_spent_by_it() {
    let board = board().await;
    let pin = board.pin(NOW).await;
    let request = |pin: &str| AttachRequest {
        credential: Credential::Pin(pin.to_owned()),
        session_uuid: "session-1".to_owned(),
        name: Some("writer".to_owned()),
        account: Some("work".to_owned()),
    };

    let attached = attach(&board.factory, at(NOW), request(&pin))
        .await
        .unwrap();
    let again = attach(&board.factory, at(NOW), request(&pin)).await;

    assert_eq!(attached.agent.name, "writer");
    assert_eq!(attached.agent.account, "work");
    assert!(attached.token.is_some());
    assert!(matches!(again, Err(AgentError::PinInvalid)));
}

#[tokio::test]
async fn a_pin_lapses() {
    let board = board().await;
    let pin = board.pin(NOW).await;

    let late = attach(
        &board.factory,
        at("2026-11-07T10:05:00"),
        AttachRequest {
            credential: Credential::Pin(pin),
            session_uuid: "s".to_owned(),
            name: None,
            account: None,
        },
    )
    .await;

    assert!(matches!(late, Err(AgentError::PinInvalid)));
}

#[tokio::test]
async fn five_wrong_pins_shut_the_door_even_to_the_right_one() {
    let board = board().await;
    let good = board.pin(NOW).await;
    let wrong = |pin: &str| AttachRequest {
        credential: Credential::Pin(pin.to_owned()),
        session_uuid: "s".to_owned(),
        name: None,
        account: None,
    };

    for _ in 0..5 {
        let outcome = attach(&board.factory, at(NOW), wrong("00000000")).await;
        assert!(matches!(
            outcome,
            Err(AgentError::PinInvalid | AgentError::PinLockedOut)
        ));
    }
    let outcome = attach(&board.factory, at(NOW), wrong(&good)).await;

    assert!(
        matches!(outcome, Err(AgentError::PinLockedOut)),
        "{outcome:?}"
    );
}

#[tokio::test]
async fn the_token_brings_the_same_agent_back_with_a_new_session() {
    let board = board().await;
    let first = board.attach("writer", "work", NOW).await;

    let again = attach(
        &board.factory,
        at("2026-11-07T11:00:00"),
        AttachRequest {
            credential: Credential::Token(first.token.clone().unwrap()),
            session_uuid: "session-resumed".to_owned(),
            name: Some("ignored".to_owned()),
            account: None,
        },
    )
    .await
    .unwrap();

    assert_eq!(again.agent.id, first.agent.id);
    assert_eq!(again.agent.name, "writer");
    assert_eq!(again.agent.session_uuid, "session-resumed");
    assert_eq!(again.token, None, "the token is shown once");
}

#[tokio::test]
async fn a_token_nobody_issued_is_refused() {
    let board = board().await;

    let outcome = attach(
        &board.factory,
        at(NOW),
        AttachRequest {
            credential: Credential::Token("nope".to_owned()),
            session_uuid: "s".to_owned(),
            name: None,
            account: None,
        },
    )
    .await;

    assert!(matches!(outcome, Err(AgentError::TokenInvalid)));
}

#[tokio::test]
async fn two_agents_asking_for_one_name_get_two_names() {
    let board = board().await;

    let first = board.attach_in("session-a", "writer", "work", NOW).await;
    let second = board.attach_in("session-b", "writer", "work", NOW).await;

    assert_eq!(first.agent.name, "writer");
    assert_eq!(second.agent.name, "writer-2");
}

#[tokio::test]
async fn a_second_pin_attach_of_the_same_session_is_the_same_agent_with_a_new_token() {
    let board = board().await;
    let first = board.attach_in("session-a", "writer", "work", NOW).await;

    let again = board
        .attach_in("session-a", "other-name", "other", "2026-11-07T11:00:00")
        .await;

    assert_eq!(again.agent.id, first.agent.id);
    assert_eq!(again.agent.name, "writer");
    assert!(again.token.is_some());
    assert_ne!(again.token, first.token);
    let old = attach(
        &board.factory,
        at(NOW),
        AttachRequest {
            credential: Credential::Token(first.token.unwrap()),
            session_uuid: "session-a".to_owned(),
            name: None,
            account: None,
        },
    )
    .await;
    assert!(matches!(old, Err(AgentError::TokenInvalid)));
    let mut db = board.db().await;
    assert_eq!(db.agents().all().await.unwrap().len(), 1);
}

#[tokio::test]
async fn a_session_id_alone_does_not_become_an_agent() {
    let board = board().await;
    board.attach_in("session-a", "writer", "work", NOW).await;

    let outcome = attach(
        &board.factory,
        at(NOW),
        AttachRequest {
            credential: Credential::Pin("00000000".to_owned()),
            session_uuid: "session-a".to_owned(),
            name: None,
            account: None,
        },
    )
    .await;

    assert!(matches!(outcome, Err(AgentError::PinInvalid)));
}

#[tokio::test]
async fn an_agent_that_holds_a_claim_is_kept_when_its_session_attaches_again() {
    let board = board().await;
    let first = board.attach_in("session-a", "writer", "work", NOW).await;
    board
        .claim(first.agent.id, node(NodeTable::Goal, 10), NOW)
        .await
        .unwrap();

    let again = board
        .attach_in("session-a", "writer", "work", "2026-11-07T11:00:00")
        .await;

    assert_eq!(again.agent.id, first.agent.id);
    assert!(again.agent.claim.is_some());
}

#[tokio::test]
async fn a_claimless_agent_unseen_for_seven_days_is_removed_and_one_holding_a_claim_is_not() {
    let board = board().await;
    let idle = board.attach_in("session-idle", "idle", "work", NOW).await;
    let holder = board
        .attach_in("session-holder", "holder", "work", NOW)
        .await;
    board
        .claim(holder.agent.id, node(NodeTable::Goal, 10), NOW)
        .await
        .unwrap();
    board
        .act(holder.agent.id, AgentAction::Pause)
        .await
        .unwrap();

    let mut db = board.db().await;
    let before = expire_unseen(&mut db, at("2026-11-14T09:59:59"))
        .await
        .unwrap();
    let after = expire_unseen(&mut db, at("2026-11-14T10:00:00"))
        .await
        .unwrap();
    db.commit().await.unwrap();

    assert_eq!((before, after), (0, 1));
    let mut db = board.db().await;
    assert!(db.agents().get(idle.agent.id).await.unwrap().is_none());
    assert!(db.agents().get(holder.agent.id).await.unwrap().is_some());
}

#[tokio::test]
async fn activity_keeps_a_claimless_agent_from_expiring() {
    let board = board().await;
    let agent = board.attach("alive", "work", NOW).await.agent.id;
    let mut db = board.db().await;
    note_activity(&mut db, agent, at("2026-11-12T10:00:00"))
        .await
        .unwrap();

    let removed = expire_unseen(&mut db, at("2026-11-14T10:00:00"))
        .await
        .unwrap();

    assert_eq!(removed, 0);
}

#[tokio::test]
async fn an_agent_with_a_child_holding_a_claim_is_kept() {
    let board = board().await;
    let parent = board.attach("parent", "work", NOW).await.agent.id;
    let mut db = board.db().await;
    let (child, _) = register_child(&mut db, parent, "kid", "client-1", at(NOW))
        .await
        .unwrap();
    db.agents()
        .set_claim(child.id, node(NodeTable::Task, 100), NOW)
        .await
        .unwrap();

    let removed = expire_unseen(&mut db, at("2026-12-31T10:00:00"))
        .await
        .unwrap();

    assert_eq!(removed, 0);
}

#[tokio::test]
async fn a_child_is_finished_through_another_agent_of_the_same_session() {
    let board = board().await;
    let first = board.attach_in("session-a", "writer", "work", NOW).await;
    let mut db = board.db().await;
    register_child(&mut db, first.agent.id, "kid", "client-1", at(NOW))
        .await
        .unwrap();
    // A second Agent of the same session, as an older attach by PIN could leave behind.
    let second = db
        .agents()
        .insert("writer-2", "work", "session-a", "digest", NOW)
        .await
        .unwrap();

    let finished = finish_child(&mut db, second, "client-1").await.unwrap();

    assert!(finished.removed);
    assert!(db
        .agents()
        .child_by_client(first.agent.id, "client-1")
        .await
        .unwrap()
        .is_none());
}

#[tokio::test]
async fn a_claim_inside_the_roots_is_taken_and_one_outside_is_refused() {
    let board = board().await;
    let agent = board.attach("writer", "work", NOW).await.agent.id;

    let inside = board
        .claim(agent, node(NodeTable::Goal, 10), NOW)
        .await
        .unwrap();
    let outside = board.claim(agent, node(NodeTable::Domain, 904), NOW).await;

    assert_eq!(inside.claim.unwrap().root, node(NodeTable::Goal, 10));
    assert!(matches!(outside, Err(AgentError::OutsideRoots(_))));
}

#[tokio::test]
async fn an_overlapping_claim_is_refused_naming_the_first_agent() {
    let board = board().await;
    let first = board.attach("writer", "work", NOW).await.agent.id;
    let second = board.attach("reviewer", "work", NOW).await.agent.id;
    board
        .claim(first, node(NodeTable::Domain, 902), NOW)
        .await
        .unwrap();

    let refused = board.claim(second, node(NodeTable::Goal, 10), NOW).await;

    match refused {
        Err(AgentError::Overlaps { holder, .. }) => assert_eq!(holder, "writer"),
        other => panic!("expected an overlap, got {other:?}"),
    }
}

#[tokio::test]
async fn a_paused_claim_frees_the_subtree_and_resuming_is_refused_while_it_is_taken() {
    let board = board().await;
    let first = board.attach("writer", "work", NOW).await.agent.id;
    let second = board.attach("reviewer", "work", NOW).await.agent.id;
    board
        .claim(first, node(NodeTable::Goal, 10), NOW)
        .await
        .unwrap();
    board.act(first, AgentAction::Pause).await.unwrap();

    board
        .claim(second, node(NodeTable::Goal, 10), NOW)
        .await
        .unwrap();
    let resumed = board.act(first, AgentAction::Resume).await;

    assert!(matches!(resumed, Err(AgentError::Overlaps { .. })));

    board.act(second, AgentAction::Release).await.unwrap();
    board.act(first, AgentAction::Resume).await.unwrap();
    assert_eq!(board.view(first).await.standing, AgentStanding::Active);
}

#[tokio::test]
async fn an_agent_sees_and_writes_its_claim_and_nothing_else() {
    let board = board().await;
    let agent = board.attach("writer", "work", NOW).await.agent.id;
    board
        .claim(agent, node(NodeTable::Goal, 10), NOW)
        .await
        .unwrap();

    let view = board.view(agent).await;

    assert!(view.map.can_write(node(NodeTable::Task, 100)));
    assert!(view.map.can_read(node(NodeTable::Goal, 10)));
    assert!(
        !view.map.can_read(node(NodeTable::Task, 101)),
        "a sibling subtree"
    );
    assert!(
        !view.map.can_read(node(NodeTable::Domain, 902)),
        "an ancestor"
    );
}

#[tokio::test]
async fn an_agent_without_a_claim_sees_nothing() {
    let board = board().await;
    let agent = board.attach("writer", "work", NOW).await.agent.id;

    let view = board.view(agent).await;

    assert_eq!(view.standing, AgentStanding::Unclaimed);
    assert!(!view.map.can_read(node(NodeTable::Task, 100)));
}

#[tokio::test]
async fn a_paused_claim_reads_and_writes_nothing() {
    let board = board().await;
    let agent = board.attach("writer", "work", NOW).await.agent.id;
    board
        .claim(agent, node(NodeTable::Goal, 10), NOW)
        .await
        .unwrap();
    board.act(agent, AgentAction::Pause).await.unwrap();

    let view = board.view(agent).await;

    assert_eq!(view.standing, AgentStanding::Paused);
    assert!(view.map.can_read(node(NodeTable::Task, 100)));
    assert!(!view.map.can_write(node(NodeTable::Task, 100)));
    assert!(!view.map.may_create_task_under(node(NodeTable::Goal, 10)));
}

#[tokio::test]
async fn a_task_moved_out_of_the_claim_leaves_the_view_at_once() {
    let board = board().await;
    let agent = board.attach("writer", "work", NOW).await.agent.id;
    board
        .claim(agent, node(NodeTable::Goal, 10), NOW)
        .await
        .unwrap();

    sqlx::query("UPDATE tasks SET parent_id = '00000000-0000-7000-8000-00000000000b' WHERE id = '00000000-0000-7000-8000-000000000064'")
        .execute(&board.pool)
        .await
        .unwrap();

    assert!(!board
        .view(agent)
        .await
        .map
        .can_read(node(NodeTable::Task, 100)));
}

#[tokio::test]
async fn a_claim_moved_under_an_older_one_is_shadowed_and_sees_nothing() {
    let board = board().await;
    let older = board.attach("writer", "work", NOW).await.agent.id;
    let younger = board.attach("reviewer", "work", NOW).await.agent.id;
    board
        .claim(older, node(NodeTable::Domain, 903), "2026-11-07T10:00:00")
        .await
        .unwrap();
    board
        .claim(younger, node(NodeTable::Goal, 10), "2026-11-07T11:00:00")
        .await
        .unwrap();

    sqlx::query("UPDATE goals SET parent_type = 'domain', parent_id = '00000000-0000-7000-8000-000000000387' WHERE id = '00000000-0000-7000-8000-00000000000a'")
        .execute(&board.pool)
        .await
        .unwrap();

    let shadowed = board.view(younger).await;
    assert_eq!(shadowed.standing, AgentStanding::Shadowed);
    assert!(!shadowed.map.can_read(node(NodeTable::Task, 100)));
    assert_eq!(board.view(older).await.standing, AgentStanding::Active);
}

#[tokio::test]
async fn a_claim_whose_root_left_the_users_roots_is_unreachable() {
    let board = board().await;
    let agent = board.attach("writer", "work", NOW).await.agent.id;
    board
        .claim(agent, node(NodeTable::Goal, 10), NOW)
        .await
        .unwrap();

    sqlx::query("DELETE FROM mcp_roots")
        .execute(&board.pool)
        .await
        .unwrap();

    let view = board.view(agent).await;
    assert_eq!(view.standing, AgentStanding::Unreachable);
    assert!(!view.map.can_read(node(NodeTable::Task, 100)));
}

#[tokio::test]
async fn a_removed_agent_has_no_view_and_its_token_is_dead() {
    let board = board().await;
    let attached = board.attach("writer", "work", NOW).await;
    board
        .act(attached.agent.id, AgentAction::Remove)
        .await
        .unwrap();

    let mut db = board.db().await;
    assert!(view(&mut db, attached.agent.id).await.unwrap().is_none());
    drop(db);
    let outcome = attach(
        &board.factory,
        at(NOW),
        AttachRequest {
            credential: Credential::Token(attached.token.unwrap()),
            session_uuid: "s".to_owned(),
            name: None,
            account: None,
        },
    )
    .await;
    assert!(matches!(outcome, Err(AgentError::TokenInvalid)));
}

#[tokio::test]
async fn a_full_window_blocks_only_that_accounts_claims_until_it_resets() {
    let board = board().await;
    let work = board.attach("writer", "work", NOW).await.agent.id;
    let home = board.attach("reviewer", "home", NOW).await.agent.id;
    board
        .claim(work, node(NodeTable::Goal, 10), NOW)
        .await
        .unwrap();
    board
        .claim(home, node(NodeTable::Goal, 11), NOW)
        .await
        .unwrap();

    board
        .report(work, "five_hour", 100.0, "2026-11-07T14:00:00", NOW)
        .await;

    let during = board.blocking("2026-11-07T12:00:00").await;
    assert_eq!(during.subtrees, vec![node(NodeTable::Goal, 10)]);
    let after = board.blocking("2026-11-07T14:00:00").await;
    assert!(after.is_none(), "it lifts at the reset by itself");
}

#[tokio::test]
async fn an_account_below_its_limit_blocks_nothing() {
    let board = board().await;
    let work = board.attach("writer", "work", NOW).await.agent.id;
    board
        .claim(work, node(NodeTable::Goal, 10), NOW)
        .await
        .unwrap();

    board
        .report(work, "five_hour", 99.0, "2026-11-07T14:00:00", NOW)
        .await;

    assert!(board.blocking(NOW).await.is_none());
}

#[tokio::test]
async fn a_manual_lock_on_an_agent_or_its_account_blocks_its_claim() {
    let board = board().await;
    let work = board.attach("writer", "work", NOW).await.agent.id;
    board
        .claim(work, node(NodeTable::Goal, 10), NOW)
        .await
        .unwrap();

    board
        .act(work, AgentAction::Lock { locked: true })
        .await
        .unwrap();
    assert_eq!(board.blocking(NOW).await.subtrees.len(), 1);
    board
        .act(work, AgentAction::Lock { locked: false })
        .await
        .unwrap();
    assert!(board.blocking(NOW).await.is_none());

    let mut db = board.db().await;
    set_account_locked(&mut db, "work", true).await.unwrap();
    db.commit().await.unwrap();
    assert_eq!(board.blocking(NOW).await.subtrees.len(), 1);
}

#[tokio::test]
async fn a_paused_claim_is_not_blocked_because_it_is_not_held() {
    let board = board().await;
    let work = board.attach("writer", "work", NOW).await.agent.id;
    board
        .claim(work, node(NodeTable::Goal, 10), NOW)
        .await
        .unwrap();
    board
        .act(work, AgentAction::Lock { locked: true })
        .await
        .unwrap();
    board.act(work, AgentAction::Pause).await.unwrap();

    assert!(board.blocking(NOW).await.is_none());
}

#[tokio::test]
async fn the_overview_says_where_each_claim_stands_and_why_an_agent_is_at_capacity() {
    let board = board().await;
    let work = board.attach("writer", "work", NOW).await.agent.id;
    board
        .claim(work, node(NodeTable::Goal, 10), NOW)
        .await
        .unwrap();
    board
        .report(work, "five_hour", 100.0, "2026-11-07T14:00:00", NOW)
        .await;

    let mut db = board.db().await;
    let overview = overview(&mut db, at(NOW)).await.unwrap();

    assert_eq!(overview.agents.len(), 1);
    assert_eq!(overview.agents[0].standing, AgentStanding::Active);
    assert_eq!(
        overview.agents[0].at_capacity,
        Some(CapacityCause::UsageLimit {
            window: "five_hour".to_owned(),
            resets_at: "2026-11-07T14:00:00".to_owned(),
        })
    );
    assert_eq!(overview.accounts[0].label, "work");
    assert_eq!(overview.accounts[0].windows[0].percent_used, 100.0);
}

#[tokio::test]
async fn a_usage_report_is_checked() {
    let board = board().await;
    let work = board.attach("writer", "work", NOW).await.agent.id;
    let mut db = board.db().await;

    let negative = report_usage(
        &mut db,
        work,
        &[UsageWindow {
            kind: "five_hour".to_owned(),
            percent_used: -1.0,
            resets_at: "2026-11-07T14:00:00".to_owned(),
        }],
        at(NOW),
    )
    .await;
    let undated = report_usage(
        &mut db,
        work,
        &[UsageWindow {
            kind: "five_hour".to_owned(),
            percent_used: 50.0,
            resets_at: "soon".to_owned(),
        }],
        at(NOW),
    )
    .await;

    assert!(matches!(negative, Err(AgentError::Invalid(_))));
    assert!(matches!(undated, Err(AgentError::Invalid(_))));
}

#[test]
fn an_instant_with_an_offset_becomes_local_time_and_one_without_is_kept() {
    assert_eq!(
        normalise_time("2026-11-07T14:00:00").unwrap(),
        "2026-11-07T14:00:00"
    );
    assert_eq!(
        normalise_time("2026-11-07T14:00:00.250").unwrap(),
        "2026-11-07T14:00:00"
    );
    assert!(normalise_time("2026-11-07T14:00:00Z").is_ok());
    assert!(normalise_time("tomorrow").is_err());
}

#[tokio::test]
async fn the_connect_token_is_checked_by_digest_and_replaced_by_a_new_one() {
    let board = board().await;
    let mut db = board.db().await;

    let first = issue_connect_token(&mut db, at(NOW)).await.unwrap();
    assert!(connect_token_is_valid(&mut db, &first, at(NOW))
        .await
        .unwrap());
    assert!(!connect_token_is_valid(&mut db, "other", at(NOW))
        .await
        .unwrap());

    let second = issue_connect_token(&mut db, at(NOW)).await.unwrap();
    assert!(!connect_token_is_valid(&mut db, &first, at(NOW))
        .await
        .unwrap());
    assert!(connect_token_is_valid(&mut db, &second, at(NOW))
        .await
        .unwrap());
}

// Child agents (Task 077, ADR 0019).

impl Board {
    async fn register_child(
        &self,
        parent: AgentId,
        client_id: &str,
    ) -> Result<(Agent, Option<String>), AgentError> {
        let mut db = self.db().await;
        let registered = register_child(&mut db, parent, "helper", client_id, at(NOW)).await?;
        db.commit().await.unwrap();
        Ok(registered)
    }

    async fn child_of(&self, parent: AgentId, client_id: &str) -> AgentId {
        self.register_child(parent, client_id).await.unwrap().0.id
    }

    async fn summary(&self, agent: AgentId) -> AgentSummary {
        let mut db = self.db().await;
        overview(&mut db, at(NOW))
            .await
            .unwrap()
            .agents
            .into_iter()
            .find(|summary| summary.agent.id == agent)
            .unwrap()
    }

    async fn agent_count(&self) -> i64 {
        sqlx::query_scalar("SELECT COUNT(*) FROM agents")
            .fetch_one(&self.pool)
            .await
            .unwrap()
    }
}

/// A parent holding Arlesh (domain 902) and one child registered under it.
async fn parent_and_child() -> (Board, AgentId, AgentId) {
    let board = board().await;
    let parent = board.attach("orchestrator", "work", NOW).await.agent.id;
    board
        .claim(parent, node(NodeTable::Domain, 902), NOW)
        .await
        .unwrap();
    let child = board.child_of(parent, "sub-1").await;
    (board, parent, child)
}

#[tokio::test]
async fn registering_again_answers_the_same_child_with_a_new_token_and_the_old_one_stops() {
    let board = board().await;
    let parent = board.attach("orchestrator", "work", NOW).await.agent.id;

    let (child, token) = board.register_child(parent, "sub-1").await.unwrap();
    let (again, rotated) = board.register_child(parent, "sub-1").await.unwrap();

    let (token, rotated) = (token.unwrap(), rotated.unwrap());
    assert_ne!(token, rotated);
    assert_eq!(child.parent_id, Some(parent));
    assert_eq!(child.account, "work");
    assert_eq!(again.id, child.id);
    let mut db = board.db().await;
    assert!(matches!(
        child_for_sub_token(&mut db, parent, &token).await,
        Err(AgentError::SubTokenInvalid)
    ));
    assert_eq!(
        child_for_sub_token(&mut db, parent, &rotated)
            .await
            .unwrap(),
        child.id
    );
}

#[tokio::test]
async fn a_child_cannot_register_children() {
    let (board, _, child) = parent_and_child().await;

    let outcome = board.register_child(child, "sub-2").await;

    assert!(matches!(outcome, Err(AgentError::NotForChild(_))));
}

#[tokio::test]
async fn a_child_claims_inside_its_parents_claim_and_not_outside_it() {
    let (board, parent, child) = parent_and_child().await;
    let outside_parent = board.attach("other", "work", NOW).await.agent.id;
    board
        .claim(outside_parent, node(NodeTable::Domain, 903), NOW)
        .await
        .unwrap();

    let inside = board.claim(child, node(NodeTable::Task, 100), NOW).await;
    let beyond = board.claim(child, node(NodeTable::Domain, 903), NOW).await;
    let above = board.claim(child, node(NodeTable::Domain, 901), NOW).await;

    assert_eq!(
        inside.unwrap().claim.unwrap().root,
        node(NodeTable::Task, 100)
    );
    assert!(matches!(beyond, Err(AgentError::OutsideParentClaim(_))));
    assert!(matches!(above, Err(AgentError::OutsideParentClaim(_))));
    assert_eq!(
        board.view(parent).await.standing,
        AgentStanding::Active,
        "the parent keeps its Claim"
    );
}

#[tokio::test]
async fn a_child_is_refused_a_siblings_subtree() {
    let (board, parent, child) = parent_and_child().await;
    let sibling = board.child_of(parent, "sub-2").await;
    board
        .claim(child, node(NodeTable::Goal, 10), NOW)
        .await
        .unwrap();

    let outcome = board.claim(sibling, node(NodeTable::Task, 100), NOW).await;
    let free = board.claim(sibling, node(NodeTable::Goal, 11), NOW).await;

    assert!(matches!(outcome, Err(AgentError::Overlaps { .. })));
    assert!(free.is_ok());
}

#[tokio::test]
async fn a_child_sees_only_its_sub_claim_and_the_parent_all_of_its_claim() {
    let (board, parent, child) = parent_and_child().await;
    board
        .claim(child, node(NodeTable::Task, 100), NOW)
        .await
        .unwrap();

    let child_view = board.view(child).await;
    let parent_view = board.view(parent).await;

    assert!(child_view.map.can_write(node(NodeTable::Task, 100)));
    assert!(!child_view.map.can_read(node(NodeTable::Task, 101)));
    assert!(parent_view.map.can_write(node(NodeTable::Task, 100)));
    assert!(parent_view.map.can_write(node(NodeTable::Task, 101)));
}

#[tokio::test]
async fn a_paused_parent_makes_the_child_read_paused_and_read_only() {
    let (board, parent, child) = parent_and_child().await;
    board
        .claim(child, node(NodeTable::Task, 100), NOW)
        .await
        .unwrap();
    board.act(parent, AgentAction::Pause).await.unwrap();

    let view = board.view(child).await;
    assert_eq!(view.standing, AgentStanding::Paused);
    assert!(view.map.can_read(node(NodeTable::Task, 100)));
    assert!(!view.map.can_write(node(NodeTable::Task, 100)));

    board.act(parent, AgentAction::Resume).await.unwrap();
    assert_eq!(board.view(child).await.standing, AgentStanding::Active);
}

#[tokio::test]
async fn a_parent_that_claims_elsewhere_leaves_the_child_unreachable() {
    let (board, parent, child) = parent_and_child().await;
    board
        .claim(child, node(NodeTable::Task, 100), NOW)
        .await
        .unwrap();
    board
        .claim(parent, node(NodeTable::Domain, 903), NOW)
        .await
        .unwrap();

    let view = board.view(child).await;

    assert_eq!(view.standing, AgentStanding::Unreachable);
    assert!(!view.map.can_read(node(NodeTable::Task, 100)));
}

#[tokio::test]
async fn a_locked_parent_puts_the_child_at_capacity_and_blocks_the_tasks_once() {
    let (board, parent, child) = parent_and_child().await;
    board
        .claim(child, node(NodeTable::Task, 100), NOW)
        .await
        .unwrap();

    board
        .act(parent, AgentAction::Lock { locked: true })
        .await
        .unwrap();

    assert_eq!(
        board.summary(child).await.at_capacity,
        Some(CapacityCause::AgentLocked)
    );
    assert_eq!(
        board.blocking(NOW).await.subtrees,
        vec![node(NodeTable::Domain, 902)],
        "the parent's Claim blocks, the sub-Claim adds nothing"
    );
}

#[tokio::test]
async fn a_child_cannot_be_locked_or_report_usage() {
    let (board, _, child) = parent_and_child().await;

    let lock = board.act(child, AgentAction::Lock { locked: true }).await;
    let mut db = board.db().await;
    let usage = report_usage(&mut db, child, &[], at(NOW)).await;

    assert!(matches!(lock, Err(AgentError::NotForChild(_))));
    assert!(matches!(usage, Err(AgentError::NotForChild(_))));
}

#[tokio::test]
async fn removing_the_parent_removes_its_children() {
    let (board, parent, _) = parent_and_child().await;
    board.child_of(parent, "sub-2").await;
    assert_eq!(board.agent_count().await, 3);

    board.act(parent, AgentAction::Remove).await.unwrap();

    assert_eq!(board.agent_count().await, 0);
}

#[tokio::test]
async fn setting_the_claimed_task_done_removes_that_child_and_not_a_sibling() {
    for done in ["done", "agentic_done"] {
        let (board, parent, child) = parent_and_child().await;
        let sibling = board.child_of(parent, "sub-2").await;
        board
            .claim(child, node(NodeTable::Task, 100), NOW)
            .await
            .unwrap();
        board
            .claim(sibling, node(NodeTable::Task, 101), NOW)
            .await
            .unwrap();

        sqlx::query(
            "UPDATE tasks SET status = ? WHERE id = '00000000-0000-7000-8000-000000000064'",
        )
        .bind(done)
        .execute(&board.pool)
        .await
        .unwrap();

        let mut db = board.db().await;
        assert!(view(&mut db, child).await.unwrap().is_none(), "{done}");
        assert!(view(&mut db, sibling).await.unwrap().is_some(), "{done}");
    }
}

#[tokio::test]
async fn a_sub_token_is_not_an_agent_token() {
    let board = board().await;
    let parent = board.attach("orchestrator", "work", NOW).await.agent.id;
    let (child, token) = board.register_child(parent, "sub-1").await.unwrap();
    let token = token.unwrap();

    let mut db = board.db().await;
    assert_eq!(agent_for_token(&mut db, &token).await.unwrap(), None);
    assert_eq!(
        child_for_sub_token(&mut db, parent, &token).await.unwrap(),
        child.id
    );
    assert!(matches!(
        child_for_sub_token(&mut db, AgentId(parent.0 + 99), &token).await,
        Err(AgentError::SubTokenInvalid)
    ));
    drop(db);
    let attached = attach(
        &board.factory,
        at(NOW),
        AttachRequest {
            credential: Credential::Token(token),
            session_uuid: "s".to_owned(),
            name: None,
            account: None,
        },
    )
    .await;
    assert!(matches!(attached, Err(AgentError::TokenInvalid)));
}

#[test]
fn a_reset_with_an_offset_is_kept_in_the_zone_the_server_was_told() {
    let zone: chrono_tz::Tz = "Asia/Kolkata".parse().unwrap();

    let kept = normalise_time_in("2026-11-07T14:00:00Z", Some(zone)).unwrap();

    // `clock::now` reads that zone, so the reset has to as well: not the machine's.
    assert_eq!(kept, "2026-11-07T19:30:00");
}
