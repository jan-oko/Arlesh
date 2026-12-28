//! Agent capacity on a Replica: the board it derives blocks and unblocks as the server's does.

use std::time::{Duration, Instant};

use arlesh_core::{
    access::model::{NodeKey, NodeTable},
    agents::{
        model::{AgentAction, AgentId, UsageWindow},
        service::{self, AttachRequest, Credential},
    },
    board::WriteOrigin,
    domains::model::{CreateDomainRequest, DomainSubtype},
    nodes::id::NodeId,
    tasks::model::TaskAgentic,
};

use super::{
    rig::ServerRig,
    tests::{fast, task, Rig},
};
use crate::{domains::DomainsPort, tasks::TasksPort};

/// Far enough ahead to be full on whatever day the test runs.
const RESETS: &str = "2999-01-01T00:00:00";

/// A server with one Agentic Task inside the Claim of an agent of the account `work`.
async fn server_with_an_agent() -> (ServerRig, AgentId) {
    let server = ServerRig::start().await;
    let bracketed = std::sync::Arc::clone(&server.bracketed);
    let factory = server.backend.factory();
    let aspect = {
        let mut db = factory.connect().await.expect("a session");
        db.domains()
            .list(Some(DomainSubtype::Aspect))
            .await
            .expect("aspects")[0]
            .id
    };
    let project: NodeId = bracketed
        .create_domain(CreateDomainRequest {
            id: None,
            title: "Capacity".into(),
            description: None,
            subtype: DomainSubtype::Project,
            parent_id: Some(aspect),
            status: None,
            knowledge_base_directory: None,
        })
        .await
        .expect("a project")
        .id
        .into();
    let mut agentic = task("Docs", "project", project.clone());
    agentic.agentic = Some(TaskAgentic::Yes);
    bracketed.create_task(agentic).await.expect("a task");

    let now = arlesh_core::clock::now();
    let pin = {
        let mut db = factory.begin().await.expect("a transaction");
        let issued = service::issue_pin(&mut db, now).await.expect("a pin");
        db.commit().await.expect("commit");
        issued.pin
    };
    let request = AttachRequest {
        credential: Credential::Pin(pin),
        session_uuid: "session".to_owned(),
        name: Some("writer".to_owned()),
        account: Some("work".to_owned()),
    };
    let agent = service::attach(factory, now, request)
        .await
        .expect("an agent")
        .agent
        .id;
    let mut db = factory.begin().await.expect("a transaction");
    let root = NodeKey::new(NodeTable::Domain, aspect.into());
    db.access()
        .add_root(root.clone())
        .await
        .expect("an MCP root");
    service::claim(&mut db, agent, root, now)
        .await
        .expect("a claim");
    db.commit().await.expect("commit");
    server.backend.record_write(WriteOrigin::Agent);
    (server, agent)
}

async fn report(server: &ServerRig, agent: AgentId, percent: f64) {
    let mut db = server
        .backend
        .factory()
        .begin()
        .await
        .expect("a transaction");
    let window = UsageWindow {
        kind: "five_hour".to_owned(),
        percent_used: percent,
        resets_at: RESETS.to_owned(),
    };
    service::report_usage(&mut db, agent, &[window], arlesh_core::clock::now())
        .await
        .expect("a report");
    db.commit().await.expect("commit");
    server.backend.record_write(WriteOrigin::Agent);
}

async fn lock(server: &ServerRig, agent: AgentId, locked: bool) {
    let mut db = server
        .backend
        .factory()
        .begin()
        .await
        .expect("a transaction");
    service::act(&mut db, agent, AgentAction::Lock { locked })
        .await
        .expect("a lock");
    db.commit().await.expect("commit");
    server.backend.record_write(WriteOrigin::User);
}

async fn blocked(rig: &Rig) -> bool {
    let local = rig.local().await;
    local
        .publisher()
        .current()
        .await
        .load
        .block_reasons
        .iter()
        .any(|reason| reason.reason == "Agents at capacity")
}

async fn until_blocked(rig: &Rig, expected: bool) {
    let start = Instant::now();
    while blocked(rig).await != expected {
        assert!(
            start.elapsed() < Duration::from_secs(20),
            "the Replica's board never read blocked = {expected}"
        );
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
}

async fn follow(server: ServerRig) -> Rig {
    let rig = Rig::over(server, |_| Vec::new(), None, false, fast()).await;
    rig.converge().await;
    rig
}

#[tokio::test(flavor = "multi_thread")]
async fn a_report_crossing_the_limit_blocks_and_unblocks_the_replicas_board() {
    let (server, agent) = server_with_an_agent().await;
    let rig = follow(server).await;
    assert!(!blocked(&rig).await);

    report(&rig.server, agent, 100.0).await;
    until_blocked(&rig, true).await;

    report(&rig.server, agent, 40.0).await;
    until_blocked(&rig, false).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_window_full_before_the_replica_connected_arrives_with_its_snapshot() {
    let (server, agent) = server_with_an_agent().await;
    report(&server, agent, 100.0).await;

    let rig = follow(server).await;

    until_blocked(&rig, true).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_lock_by_hand_reaches_the_replicas_board_both_ways() {
    let (server, agent) = server_with_an_agent().await;
    let rig = follow(server).await;

    lock(&rig.server, agent, true).await;
    until_blocked(&rig, true).await;

    lock(&rig.server, agent, false).await;
    until_blocked(&rig, false).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_report_that_moves_no_agents_capacity_does_not_derive_the_replicas_board_again() {
    let (server, agent) = server_with_an_agent().await;
    let rig = follow(server).await;
    let local = rig.local().await;
    tokio::time::sleep(Duration::from_millis(500)).await;
    let fence = local.publisher().fence().revision;
    let seq = rig.server.seq();

    report(&rig.server, agent, 40.0).await;
    rig.server.published_after(seq).await;
    tokio::time::sleep(Duration::from_millis(500)).await;

    assert_eq!(local.publisher().fence().revision, fence);
}
