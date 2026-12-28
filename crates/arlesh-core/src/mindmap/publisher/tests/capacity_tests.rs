//! Agent capacity reaching the published board: every way it changes is a publication that adds or
//! removes the derived block, and a change that moves no agent's capacity changes nothing.

use super::*;
use crate::access::model::{NodeKey, NodeTable};
use crate::agents::{
    model::{AgentAction, AgentId, UsageWindow},
    service::{self, AttachRequest, Credential},
};
use crate::nodes::id::tid;

const AGENTIC_TASK: &str = "INSERT INTO tasks (id, title, parent_type, parent_id, status, agentic) VALUES ('00000000-0000-7000-8000-000000000064', 'Docs', 'domain', '00000000-0000-7000-8000-000000000386', 'agentic_todo', 1)";
const ROOT: &str = "INSERT INTO mcp_roots (node_kind, node_id) VALUES ('domain', '00000000-0000-7000-8000-000000000385')";

/// A board with one Agentic Task, and an agent of the account `work` that has attached.
async fn board_with_an_agent() -> (Rig, AgentId) {
    let rig = rig(TestClock::at(13, 12), &[AGENTIC_TASK, ROOT]).await;
    let pin = {
        let mut db = rig.factory.begin().await.unwrap();
        let issued = service::issue_pin(&mut db, moment(13, 12)).await.unwrap();
        db.commit().await.unwrap();
        issued.pin
    };
    let request = AttachRequest {
        credential: Credential::Pin(pin),
        session_uuid: "session".to_owned(),
        name: Some("writer".to_owned()),
        account: Some("work".to_owned()),
    };
    let attached = service::attach(&rig.factory, moment(13, 12), request)
        .await
        .unwrap();
    rig.publisher.current().await;
    (rig, attached.agent.id)
}

impl Rig {
    /// Lets the publisher catch up with everything written so far, and answers its `seq`.
    async fn settled(&self) -> u64 {
        while !self.quiet_after(self.publisher.latest().unwrap().seq).await {}
        self.publisher.latest().unwrap().seq
    }

    async fn claim(&self, agent: AgentId) {
        let mut db = self.factory.begin().await.unwrap();
        let root = NodeKey::new(NodeTable::Domain, tid(902));
        service::claim(&mut db, agent, root, moment(13, 12))
            .await
            .unwrap();
        db.commit().await.unwrap();
        self.publisher.record_write(WriteOrigin::Agent);
    }

    async fn act(&self, agent: AgentId, action: AgentAction) {
        let mut db = self.factory.begin().await.unwrap();
        service::act(&mut db, agent, action).await.unwrap();
        db.commit().await.unwrap();
        self.publisher.record_write(WriteOrigin::User);
    }

    async fn lock_account(&self, locked: bool) {
        let mut db = self.factory.begin().await.unwrap();
        service::set_account_locked(&mut db, "work", locked)
            .await
            .unwrap();
        db.commit().await.unwrap();
        self.publisher.record_write(WriteOrigin::User);
    }

    async fn report(&self, agent: AgentId, percent: f64, resets: &str) {
        let mut db = self.factory.begin().await.unwrap();
        let window = UsageWindow {
            kind: "five_hour".to_owned(),
            percent_used: percent,
            resets_at: resets.to_owned(),
        };
        service::report_usage(&mut db, agent, &[window], moment(13, 12))
            .await
            .unwrap();
        db.commit().await.unwrap();
        self.publisher.record_write(WriteOrigin::Agent);
    }

    /// Whether the latest publication holds the capacity block.
    fn blocked(&self) -> bool {
        self.publisher
            .latest()
            .unwrap()
            .load
            .block_reasons
            .iter()
            .any(|reason| reason.reason == "Agents at capacity")
    }

    /// The `block_reasons` change of the events after `seq`.
    async fn block_changes(&self, seq: u64) -> Vec<Value> {
        self.next(seq)
            .await
            .into_iter()
            .filter_map(|event| event["changes"].get("block_reasons").cloned())
            .collect()
    }
}

const LATER: &str = "2026-11-13T13:00:00";

#[tokio::test]
async fn a_report_crossing_the_limit_publishes_the_block_and_its_lifting() {
    let (rig, agent) = board_with_an_agent().await;
    rig.claim(agent).await;
    let seq = rig.settled().await;

    rig.report(agent, 100.0, LATER).await;
    assert_eq!(rig.block_changes(seq).await.len(), 1);
    assert!(rig.blocked());

    let seq = rig.settled().await;
    rig.report(agent, 40.0, LATER).await;
    assert_eq!(rig.block_changes(seq).await.len(), 1);
    assert!(!rig.blocked());
}

#[tokio::test]
async fn a_window_that_resets_by_the_clock_is_published_with_no_write() {
    let (rig, agent) = board_with_an_agent().await;
    rig.claim(agent).await;
    rig.report(agent, 100.0, LATER).await;
    let seq = rig.settled().await;
    assert!(rig.blocked());

    rig.clock.tick_at(13, 14);

    assert_eq!(rig.block_changes(seq).await.len(), 1);
    assert!(!rig.blocked());
}

#[tokio::test]
async fn a_lock_by_hand_on_the_agent_or_its_account_is_published_both_ways() {
    let (rig, agent) = board_with_an_agent().await;
    rig.claim(agent).await;

    for locked in [true, false] {
        let seq = rig.settled().await;
        rig.act(agent, AgentAction::Lock { locked })
            .await;
        assert_eq!(rig.block_changes(seq).await.len(), 1);
        assert_eq!(rig.blocked(), locked);
    }
    for locked in [true, false] {
        let seq = rig.settled().await;
        rig.lock_account(locked).await;
        assert_eq!(rig.block_changes(seq).await.len(), 1);
        assert_eq!(rig.blocked(), locked);
    }
}

#[tokio::test]
async fn a_claim_by_an_agent_at_capacity_is_published_and_so_is_its_release() {
    let (rig, agent) = board_with_an_agent().await;
    rig.report(agent, 100.0, LATER).await;
    let seq = rig.settled().await;
    assert!(!rig.blocked());

    rig.claim(agent).await;
    assert_eq!(rig.block_changes(seq).await.len(), 1);
    assert!(rig.blocked());

    let seq = rig.settled().await;
    rig.act(agent, AgentAction::Release).await;
    assert_eq!(rig.block_changes(seq).await.len(), 1);
    assert!(!rig.blocked());
}

#[tokio::test]
async fn a_report_that_moves_no_agents_capacity_changes_nothing() {
    let (rig, agent) = board_with_an_agent().await;
    rig.claim(agent).await;
    let seq = rig.settled().await;

    rig.report(agent, 40.0, LATER).await;

    for event in rig.next(seq).await {
        assert_eq!(event["changes"], serde_json::json!({}), "{event}");
    }
}
