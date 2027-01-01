//! How long a press takes to show on a real board. Not run by CI: it needs a copy of a database,
//! which it writes to.
//!
//! `ARLESH_BENCH_DB=/path/to/copy.db cargo test -p arlesh-backend --features replica --lib
//! press_bench -- --ignored --nocapture`

use std::time::{Duration, Instant};

use arlesh_core::{
    database::open::{open, OpenMode},
    error::WireError,
    nodes::{
        gestures::GestureName,
        id::{NodeId, RowId},
    },
    tasks::rules::{gestures::StatusStep, leaf::reads_as_stored},
};

use super::{
    rig::ServerRig,
    sync::Timings,
    tests::{fast, Rig},
};
use crate::{gestures::GesturesPort, node_gestures::NodeGesturesPort};

async fn quiet(rig: &Rig) {
    let mut seen = rig.published.lock().expect("lock").len();
    loop {
        tokio::time::sleep(Duration::from_secs(2)).await;
        let now = rig.published.lock().expect("lock").len();
        if now == seen {
            return;
        }
        seen = now;
    }
}

/// Waits for the window's mark on `id` to go: the queue has let it go and the board holding the
/// outcome is published.
async fn unmarked(rig: &Rig, id: &NodeId, started: Instant) -> Duration {
    let id = id.to_string();
    let local = rig.local().await;
    loop {
        let told = rig.pendings.lock().expect("lock").last().cloned();
        let node = told
            .unwrap_or_default()
            .nodes
            .into_iter()
            .find(|node| node.id == id);
        let shown = local.publisher().head().map(|head| head.revision);
        match node {
            None => return started.elapsed(),
            Some(node) if node.until.is_some() && node.until <= shown => return started.elapsed(),
            Some(_) => tokio::time::sleep(Duration::from_millis(1)).await,
        }
    }
}

/// Presses `id` once and prints when each stage arrived.
async fn measure(rig: &Rig, label: &str, id: &NodeId) -> bool {
    let items = rig.items.lock().expect("lock").len();
    let published = rig.published.lock().expect("lock").len();
    let logged = rig.replica.press_timings().last().map(|press| press.seq);
    let started = Instant::now();
    let pressed = rig
        .replica
        .step_task_status(id.clone(), StatusStep::Advance, Some(true))
        .await;
    if pressed.is_err() {
        // A Task the rules will not step: not a press to time.
        return false;
    }
    let answered = started.elapsed();
    while rig.published.lock().expect("lock").len() == published {
        tokio::time::sleep(Duration::from_millis(1)).await;
    }
    let board = started.elapsed();
    let marked = unmarked(rig, id, started).await;
    quiet(rig).await;
    let painted = rig.items.lock().expect("lock").len() - items;
    let publications = rig.published.lock().expect("lock").len() - published;
    let press = rig
        .replica
        .press_timings()
        .into_iter()
        .rfind(|press| Some(press.seq) != logged)
        .expect("the press's log");
    println!(
        "{label}: mark gone {marked:?} item {:?} answered {answered:?} board {board:?} (read {:?} derive {:?} write {:?} queued {:?}) items {painted} publications {publications}",
        press.item, press.turn.read, press.turn.derive, press.write, press.queue_wait,
    );
    true
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "needs ARLESH_BENCH_DB, a copy of a database"]
async fn press_bench() {
    let path = std::env::var("ARLESH_BENCH_DB").expect("ARLESH_BENCH_DB names a copy");
    let factory = open(
        std::path::Path::new(&path),
        OpenMode::Write {
            client: "press-bench".parse().expect("a client name"),
            force: false,
        },
    )
    .await
    .expect("the copy opens");
    let timings = Timings {
        settle_wait: Duration::from_secs(120),
        ahead_limit: Duration::from_secs(120),
        ..fast()
    };
    let server = ServerRig::over(factory).await;
    let rig = Rig::over(server, |_| Vec::new(), None, false, timings).await;
    rig.local().await;
    quiet(&rig).await;
    let load = rig
        .local()
        .await
        .publisher()
        .latest()
        .expect("a board")
        .load
        .clone();
    println!("{} tasks on the board", load.tasks.len());
    let leaf = |id: &NodeId| !load.tasks.iter().any(|task| &task.parent_id == id);
    let leaves: Vec<NodeId> = load
        .tasks
        .iter()
        .filter(|task| task.id.stored().is_some() && reads_as_stored(task, !leaf(&task.id)))
        .map(|task| task.id.clone())
        .collect();
    let mut stepped = Vec::new();
    for id in &leaves {
        // A Task with a wait or a flow beneath it passes for a leaf here and is not painted.
        let painted = rig.items.lock().expect("lock").len();
        if stepped.len() < 8
            && measure(&rig, "task", id).await
            && rig.items.lock().expect("lock").len() > painted
        {
            stepped.push(id.clone());
        }
    }
    let parent = load
        .tasks
        .iter()
        .find(|task| task.id.stored().is_some() && !leaf(&task.id));
    if let Some(parent) = parent {
        measure(&rig, "parent", &parent.id).await;
    }
    // A leaf, a Task with only waits beneath it and one with sub-tasks, each by its own name.
    let has_task = |id: &NodeId| load.tasks.iter().any(|task| &task.parent_id == id);
    let has_wait = |id: &NodeId| load.expectations.iter().any(|wait| &wait.parent_id == id);
    for (label, waits, tasks) in [
        ("class leaf", false, false),
        ("class wait beneath", true, false),
        ("class sub-tasks", false, true),
    ] {
        let mut timed = 0;
        for task in load
            .tasks
            .iter()
            .filter(|task| task.id.stored().is_some() && !task.compound && !task.status.is_done())
        {
            if timed < 5
                && has_wait(&task.id) == waits
                && has_task(&task.id) == tasks
                && measure(&rig, label, &task.id).await
            {
                timed += 1;
            }
        }
    }
    // Three presses as fast as each is answered.
    if let Some(id) = stepped.first() {
        let before = rig.items.lock().expect("lock").len();
        for _ in 0..3 {
            let started = Instant::now();
            rig.replica
                .step_task_status(id.clone(), StatusStep::Advance, Some(true))
                .await
                .expect("a step");
            let item = rig
                .items
                .lock()
                .expect("lock")
                .last()
                .map(|item| item.items[0].fields.get("status").cloned());
            println!(
                "quick press: item and answer in {:?}, shows {item:?}",
                started.elapsed()
            );
        }
        quiet(&rig).await;
        println!(
            "quick presses painted {} items",
            rig.items.lock().expect("lock").len() - before
        );
    }
}

/// Presses again while the one before is still being derived and settled.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "needs ARLESH_BENCH_DB, a copy of a database"]
async fn busy_press_bench() {
    let path = std::env::var("ARLESH_BENCH_DB").expect("ARLESH_BENCH_DB names a copy");
    let factory = open(
        std::path::Path::new(&path),
        OpenMode::Write {
            client: "press-bench".parse().expect("a client name"),
            force: false,
        },
    )
    .await
    .expect("the copy opens");
    let timings = Timings {
        settle_wait: Duration::from_secs(120),
        ahead_limit: Duration::from_secs(120),
        ..Timings::default()
    };
    let server = ServerRig::over(factory).await;
    let rig = Rig::over(server, |_| Vec::new(), None, false, timings).await;
    rig.local().await;
    quiet(&rig).await;
    let load = rig
        .local()
        .await
        .publisher()
        .latest()
        .expect("a board")
        .load
        .clone();
    println!("{} tasks on the board", load.tasks.len());
    let leaves: Vec<NodeId> = load
        .tasks
        .iter()
        .filter(|task| task.id.stored().is_some() && !task.compound && !task.status.is_done())
        .filter(|task| !load.tasks.iter().any(|other| other.parent_id == task.id))
        .map(|task| task.id.clone())
        .collect();
    let mut all = Vec::new();
    for gap in [100u64, 300, 700, 1000, 1500, 2000, 2500] {
        for index in 0..8 {
            let id = leaves[index % 4].clone();
            let started = Instant::now();
            let pressed = rig
                .replica
                .step_task_status(id, StatusStep::Advance, Some(true))
                .await;
            if pressed.is_err() {
                continue;
            }
            let took = started.elapsed();
            let turn = rig
                .replica
                .press_timings()
                .last()
                .map(|press| (press.turn.read, press.turn.derive));
            println!("gap {gap} ms #{index}: item and answer in {took:?}; a board read and derive {turn:?}");
            all.push(took);
            tokio::time::sleep(Duration::from_millis(gap)).await;
        }
        quiet(&rig).await;
    }
    all.sort();
    println!(
        "presses {} median {:?} p90 {:?} max {:?} over100 {}",
        all.len(),
        all[all.len() / 2],
        all[all.len() * 9 / 10],
        all[all.len() - 1],
        all.iter()
            .filter(|took| **took > Duration::from_millis(100))
            .count()
    );
}

/// How long a cut-paste and a copy-paste take to show and to land, one subtree and then twenty
/// leaves.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "needs ARLESH_BENCH_DB, a copy of a database"]
async fn paste_bench() {
    let path = std::env::var("ARLESH_BENCH_DB").expect("ARLESH_BENCH_DB names a copy");
    let factory = open(
        std::path::Path::new(&path),
        OpenMode::Write {
            client: "press-bench".parse().expect("a client name"),
            force: false,
        },
    )
    .await
    .expect("the copy opens");
    let timings = Timings {
        settle_wait: Duration::from_secs(120),
        ahead_limit: Duration::from_secs(120),
        ..fast()
    };
    let server = ServerRig::over(factory).await;
    let rig = Rig::over(server, |_| Vec::new(), None, false, timings).await;
    rig.local().await;
    quiet(&rig).await;
    let load = rig
        .local()
        .await
        .publisher()
        .latest()
        .expect("a board")
        .load
        .clone();
    println!(
        "{} tasks, {} goals on the board",
        load.tasks.len(),
        load.goals.len()
    );
    let beneath = |id: &NodeId| {
        let mut found = vec![id.clone()];
        let mut next = 0;
        while next < found.len() {
            let parent = found[next].clone();
            found.extend(
                load.tasks
                    .iter()
                    .filter(|task| task.parent_id == parent)
                    .map(|task| task.id.clone()),
            );
            next += 1;
        }
        found.len()
    };
    let mut stored: Vec<_> = load
        .tasks
        .iter()
        .filter(|task| task.id.stored().is_some())
        .collect();
    stored.sort_by_key(|task| std::cmp::Reverse(beneath(&task.id)));
    let targets: Vec<_> = load
        .domains
        .iter()
        .filter(|domain| domain.subtype == "project")
        .map(|domain| domain.id)
        .collect();
    let leaves: Vec<_> = stored
        .iter()
        .rev()
        .filter(|task| beneath(&task.id) == 1)
        .map(|task| task.id.clone())
        .collect();
    let subtrees: Vec<_> = stored.iter().take(6).map(|task| task.id.clone()).collect();
    for (label, nodes, wanted) in [("one subtree", subtrees, 1), ("leaves", leaves, 20)] {
        let mut chosen: Vec<NodeId> = Vec::new();
        'nodes: for node in nodes {
            if chosen.len() == wanted {
                break;
            }
            // Only a node that may go there: tried alone and taken back.
            for target in &targets {
                if paste(&rig, "move", std::slice::from_ref(&node), *target)
                    .await
                    .is_ok()
                {
                    chosen.push(node);
                    quiet(&rig).await;
                    continue 'nodes;
                }
            }
        }
        for op in ["move", "duplicate"] {
            for target in targets.iter().skip(1) {
                let items = rig.items.lock().expect("lock").len();
                let published = rig.published.lock().expect("lock").len();
                let started = Instant::now();
                let pasting = paste(&rig, op, &chosen, *target);
                let item = async {
                    while rig.items.lock().expect("lock").len() == items {
                        tokio::time::sleep(Duration::from_millis(1)).await;
                    }
                    started.elapsed()
                };
                let board = async {
                    while rig.published.lock().expect("lock").len() == published {
                        tokio::time::sleep(Duration::from_millis(1)).await;
                    }
                    started.elapsed()
                };
                let (answered, item, board) = tokio::join!(
                    async { (pasting.await, started.elapsed()) },
                    async { tokio::time::timeout(Duration::from_secs(10), item).await },
                    board
                );
                if answered.0.is_err() {
                    continue;
                }
                let write = rig.replica.press_timings().last().map(|press| press.write);
                println!(
                    "{label} {op}: {} node(s), subtree {}: item {item:?} answered {:?} board {board:?} write {write:?}",
                    chosen.len(),
                    chosen.first().map(&beneath).unwrap_or_default(),
                    answered.1
                );
                quiet(&rig).await;
                break;
            }
        }
    }
}

/// Pastes `nodes` under `target`: moves them (`move`) or copies them (`duplicate`).
async fn paste(rig: &Rig, op: &str, nodes: &[NodeId], target: RowId) -> Result<(), WireError> {
    let steps = nodes
        .iter()
        .enumerate()
        .map(|(position, id)| {
            let step = if op == "move" {
                serde_json::json!({
                    "op": "move", "kind": "task", "id": id,
                    "parent_kind": "project", "parent": target, "position": position,
                })
            } else {
                serde_json::json!({
                    "op": "duplicate", "kind": "task", "id": id,
                    "parent_kind": "project", "parent_id": target, "position": position,
                })
            };
            serde_json::from_value(step)
            .expect("a step")
        })
        .collect();
    rig.replica
        .run_gesture(GestureName::Paste, steps)
        .await
        .map(|_| ())
}
