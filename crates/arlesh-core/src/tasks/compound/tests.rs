use super::*;
use crate::database::session::SessionFactory;
use crate::database::DatabasePool;
use crate::nodes::board::StoredBoard;
use crate::nodes::id::{tid, RowId};
use crate::tasks::model::{AgenticStatus, Status};
use sqlx::sqlite::SqlitePoolOptions;

async fn scratch_pool() -> DatabasePool {
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect("sqlite::memory:")
        .await
        .expect("failed to open in-memory SQLite");
    crate::database::run_migrations(&pool)
        .await
        .expect("migrations failed");
    // Rows are written directly, parents and tags included, without the rows they would name.
    sqlx::query("PRAGMA foreign_keys = OFF")
        .execute(&pool)
        .await
        .expect("pragma");
    pool
}

async fn task(pool: &DatabasePool, id: i64, parent: (&str, i64), status: &str, extra: &str) {
    sqlx::query(&format!(
        "INSERT INTO tasks (id, title, parent_type, parent_id, status{}) VALUES (?, 't', ?, ?, ?{})",
        if extra.is_empty() { "" } else { ", " },
        if extra.is_empty() { String::new() } else { format!(", {extra}") }
    ))
    .bind(tid(id))
    .bind(parent.0)
    .bind(tid(parent.1))
    .bind(status)
    .execute(pool)
    .await
    .expect("insert task");
}

fn now() -> NaiveDateTime {
    chrono::NaiveDate::from_ymd_opt(2026, 11, 21)
        .and_then(|date| date.and_hms_opt(12, 0, 0))
        .expect("a date")
}

/// A board with every shape of Task: leaves in each status, a parent with children, a Compound
/// Task, an Asynchronous one, a Task that holds a wait, and one that holds a Commitment.
async fn seeded() -> (SessionFactory, Vec<(RowId, bool)>) {
    let pool = scratch_pool().await;
    task(&pool, 1, ("domain", 90), "todo", "").await;
    task(&pool, 2, ("domain", 90), "started", "").await;
    task(&pool, 3, ("domain", 90), "done", "").await;
    task(&pool, 4, ("domain", 90), "agentic_todo", "").await;
    task(&pool, 5, ("domain", 90), "todo", "").await; // a parent
    task(&pool, 6, ("task", 5), "in_progress", "").await;
    task(&pool, 7, ("task", 5), "todo", "").await;
    task(&pool, 8, ("domain", 90), "todo", "").await; // compound
    task(&pool, 9, ("task", 8), "done", "").await;
    task(&pool, 10, ("domain", 90), "todo", "").await; // asynchronous
    task(&pool, 11, ("domain", 90), "on_agent", "").await; // holds a wait
    task(&pool, 12, ("domain", 90), "todo", "").await; // holds a Commitment
    sqlx::query("UPDATE tasks SET compound = 1 WHERE id = ?")
        .bind(tid(8))
        .execute(&pool)
        .await
        .expect("compound");
    sqlx::query("UPDATE tasks SET asynchronous = 1 WHERE id = ?")
        .bind(tid(10))
        .execute(&pool)
        .await
        .expect("asynchronous");
    sqlx::query(
        "INSERT INTO expectations (id, title, parent_type, parent_id, agentic, agentic_question, status) \
         VALUES (?, 'question', 'task', ?, 1, 1, 'pending')",
    )
    .bind(tid(50))
    .bind(tid(11))
    .execute(&pool)
    .await
    .expect("wait");
    sqlx::query(
        "INSERT INTO commitments (id, title, parent_type, parent_id) VALUES (?, 'c', 'task', ?)",
    )
    .bind(tid(60))
    .bind(tid(12))
    .execute(&pool)
    .await
    .expect("commitment");
    // A Task a Habit targets: each iteration's root hangs under it, with no row beneath it.
    task(&pool, 13, ("domain", 90), "todo", "").await;
    let flow = tid(70).to_string();
    sqlx::query(
        "INSERT INTO flows (id, title, instance_type, parent_type, parent_id, target_type, target_id,
                            flow_duration_n, flow_duration_kind)
         VALUES (?, 'habit', 'task', 'domain', ?, 'task', ?, 1, 'week')",
    )
    .bind(&flow)
    .bind(tid(90).to_string())
    .bind(tid(13).to_string())
    .execute(&pool)
    .await
    .expect("habit");
    sqlx::query(
        "INSERT INTO flow_recurrences (flow_id, start_scope_id, gap_n, gap_kind, clock, miss_policy)
         VALUES (?, '{\"kind\":\"week\",\"date\":\"2026-11-15\"}', 1, 'week', 'interval', NULL)",
    )
    .bind(&flow)
    .execute(&pool)
    .await
    .expect("recurrence");
    sqlx::query(
        "INSERT INTO flow_tasks (id, flow_id, title, parent_type, parent_id)
         VALUES (?, ?, 'item', 'flow', ?)",
    )
    .bind(tid(71).to_string())
    .bind(&flow)
    .bind(&flow)
    .execute(&pool)
    .await
    .expect("item");
    // A delegated Task that is not Compound.
    task(&pool, 14, ("domain", 90), "todo", "").await;
    sqlx::query("UPDATE tasks SET delegate_kind = 'person', delegate_id = ? WHERE id = ?")
        .bind(tid(80).to_string())
        .bind(tid(14))
        .execute(&pool)
        .await
        .expect("delegate");
    // Only an archived child; only an Info beneath.
    task(&pool, 15, ("domain", 90), "todo", "").await;
    task(&pool, 16, ("task", 15), "todo", "").await;
    sqlx::query("UPDATE tasks SET archival = 'archived' WHERE id = ?")
        .bind(tid(16))
        .execute(&pool)
        .await
        .expect("archived");
    task(&pool, 17, ("domain", 90), "todo", "").await;
    sqlx::query("INSERT INTO infos (body, parent_type, parent_id) VALUES ('note', 'task', ?)")
        .bind(tid(17).to_string())
        .execute(&pool)
        .await
        .expect("info");
    // A stored Task written under the Habit's host and hung on an occurrence of it.
    task(&pool, 18, ("task", 13), "in_progress", "").await;
    sqlx::query(
        "INSERT INTO derived_children (flow_id, parent_kind, parent_key, child_type, child_id)
         VALUES (?, 'task', 'flow_root:x', 'task', ?)",
    )
    .bind(&flow)
    .bind(tid(18).to_string())
    .execute(&pool)
    .await
    .expect("hung child");
    let leaves = [1, 2, 3, 4, 6, 7, 9, 14, 17, 18].map(|n| (tid(n), true));
    let parents = [5, 8, 10, 11, 12, 13, 15].map(|n| (tid(n), false));
    (
        SessionFactory::new(pool),
        leaves.into_iter().chain(parents).collect(),
    )
}

#[tokio::test]
async fn a_leaf_is_served_as_the_derived_board_serves_it() {
    let (factory, tasks) = seeded().await;
    let mut db = factory.begin().await.expect("session");
    for (row, is_leaf) in tasks {
        let id = NodeId::Stored(row);
        let served = serve(&mut db, &id, now()).await.expect("serve");
        let from_board = serve_from_board(&mut db, &id, now()).await.expect("board");
        assert_eq!(served, from_board, "{row} served");
        let closed = require_closed(&mut db, &id, now())
            .await
            .map_err(|error| error.to_string());
        let closed_on_board = require_closed_from_board(&mut db, &id, now())
            .await
            .map_err(|error| error.to_string());
        assert_eq!(closed, closed_on_board, "{row} closing");
        let fast = stored_leaf(&mut db, &id).await.expect("leaf");
        assert_eq!(fast.is_some(), is_leaf, "{row} leaf-ness");
    }
}

/// The reading the board gives the Task a Habit targets is the one the fast path would miss, so
/// the case is pinned on its own: its open occurrence is a sub-item with no row beneath the Task.
#[tokio::test]
async fn a_task_a_habit_targets_reads_its_open_occurrence() {
    let (factory, _) = seeded().await;
    let mut db = factory.begin().await.expect("session");
    let id = NodeId::Stored(tid(13));
    let served = serve(&mut db, &id, now()).await.expect("serve");
    assert!(
        served.expect("held").sub_items.open > 0,
        "the occurrence is open beneath the Task"
    );
    assert!(require_closed(&mut db, &id, now()).await.is_err());
}

#[tokio::test]
async fn a_task_the_board_does_not_hold_is_served_as_none() {
    let (factory, _) = seeded().await;
    let mut db = factory.begin().await.expect("session");
    let missing = NodeId::Stored(tid(777));
    assert_eq!(serve(&mut db, &missing, now()).await.expect("serve"), None);
}

#[tokio::test]
async fn require_closed_refuses_a_parent_with_open_items_and_lets_a_leaf_through() {
    let (factory, _) = seeded().await;
    let mut db = factory.begin().await.expect("session");
    require_closed(&mut db, &NodeId::Stored(tid(1)), now())
        .await
        .expect("a leaf closes");
    assert!(require_closed(&mut db, &NodeId::Stored(tid(5)), now())
        .await
        .is_err());
}

/// What a corpus Task carries of its own, as a column assignment.
const TRAITS: [&str; 7] = [
    "title = title",
    "compound = 1",
    "asynchronous = 1",
    "delegate_kind = 'person', delegate_id = '00000000-0000-7000-8000-000000000080'",
    "archival = 'backlog'",
    "archival = 'archived'",
    // A window that closed before `now`.
    "time_scope_start_id = '{\"kind\":\"week\",\"date\":\"2026-11-01\"}', \
     time_scope_end_id = '{\"kind\":\"week\",\"date\":\"2026-11-01\"}', \
     on_scope_exit = 'archive'",
];

/// What hangs directly beneath a corpus Task, as the insert that puts it there (`?1` its id, `?2`
/// the Task's). Empty for nothing.
const BENEATH: [&str; 5] = [
    "",
    "INSERT INTO expectations (id, title, parent_type, parent_id, agentic, agentic_question, status)
     VALUES (?1, 'q', 'task', ?2, 1, 1, 'pending')",
    "INSERT INTO tasks (id, title, parent_type, parent_id, status)
     VALUES (?1, 'child', 'task', ?2, 'in_progress')",
    "INSERT INTO commitments (id, title, parent_type, parent_id) VALUES (?1, 'c', 'task', ?2)",
    // A Flow aimed here that does not recur, archived or not: it derives nothing.
    "INSERT INTO flows (id, title, instance_type, parent_type, parent_id, target_type, target_id,
                        flow_duration_n, flow_duration_kind, archived_at)
     VALUES (?1, 'h', 'task', 'domain', '00000000-0000-7000-8000-000000000090', 'task', ?2, 1, 'week',
             '2026-11-01T00:00:00Z')",
];

/// Every stored status against every trait of its own and everything that can hang beneath it:
/// whatever [`reads_as_stored`] lets through, the derived board serves as the row says. A rule
/// that starts deriving a status from something else fails here.
#[tokio::test]
async fn what_reads_as_stored_is_served_so_by_the_derived_board() {
    let pool = scratch_pool().await;
    let statuses = [
        "todo",
        "in_progress",
        "started",
        "done",
        "agentic_todo",
        "on_agent",
        "doing",
        "agentic_done",
    ];
    let mut cases = Vec::new();
    let mut next = 1000;
    for status in statuses {
        for (own, assignment) in TRAITS.iter().enumerate() {
            for (below, insert) in BENEATH.iter().enumerate() {
                let (id, child) = (next, next + 1);
                next += 2;
                task(&pool, id, ("domain", 90), status, "").await;
                sqlx::query(&format!("UPDATE tasks SET {assignment} WHERE id = ?"))
                    .bind(tid(id))
                    .execute(&pool)
                    .await
                    .expect("trait");
                if !insert.is_empty() {
                    sqlx::query(insert)
                        .bind(tid(child))
                        .bind(tid(id))
                        .execute(&pool)
                        .await
                        .expect("beneath");
                }
                cases.push((tid(id), status, own, below));
            }
        }
    }
    let factory = SessionFactory::new(pool);
    let mut db = factory.begin().await.expect("session");
    let load = crate::mindmap::load(&mut db, now()).await.expect("board");
    for (row, status, own, below) in cases {
        let id = NodeId::Stored(row);
        let case = format!("{status}, trait {own}, beneath {below}");
        let served = load.tasks.iter().find(|task| task.id == id).expect("held");
        let leaf = stored_leaf(&mut db, &id).await.expect("leaf");
        if let Some(stored) = &leaf {
            assert_eq!(served.status, stored.status, "{case}: status");
            assert_eq!(
                read_sub_items(&load, &id),
                SubItems::default(),
                "{case}: sub-items"
            );
        }
        // Neither Compound, nor Asynchronous, nor holding anything.
        assert_eq!(
            leaf.is_some(),
            own != 1 && own != 2 && below == 0,
            "{case}: leaf-ness"
        );
        // The Agentic case the fast path must not answer: stored On Agent, served Review.
        if status == "on_agent" && own == 0 && below == 1 {
            assert_eq!(
                served.status,
                Status::Agentic(AgenticStatus::Review),
                "{case}"
            );
        }
    }
}

/// Why [`own_part`] leaves the Task `row` to the whole board, or `None` when it reads it.
async fn unreadable(
    db: &mut Db<Transactional>,
    row: RowId,
) -> Option<crate::tasks::rules::subtree::Unreadable> {
    let domains = db.domains().list(None).await.expect("domains");
    let flows = db.flows().list().await.expect("flows");
    let stored = StoredBoard::read(db).await.expect("rows");
    crate::tasks::rules::subtree::cut(stored, &domains, &flows, row).err()
}

/// Asserts the Task `row` reads from its own part of the board exactly as from `board`, and is
/// refused Done alike. `false` when that part cannot speak for it.
async fn reads_alike(
    db: &mut Db<Transactional>,
    board: &MindmapLoad,
    row: RowId,
    case: &str,
) -> bool {
    let id = NodeId::Stored(row);
    let Some(own) = own_part(db, &id, now()).await.expect("own part") else {
        return false;
    };
    assert_eq!(
        served_in(&own, &id),
        served_in(board, &id),
        "{case}: served"
    );
    let closing = |load: &MindmapLoad| require_closed_in(load, &id).map_err(|e| e.to_string());
    assert_eq!(closing(&own), closing(board), "{case}: closing");
    true
}

/// Rows of a shape: `?1` and `?2` are two fresh ids, `?3` the Task the shape is about.
type Shape = &'static [&'static str];

/// What can hang beneath a Task, beyond [`BENEATH`].
const DEEPER: [Shape; 8] = [
    // A finished child over an open grandchild.
    &[
        "INSERT INTO tasks (id, title, parent_type, parent_id, status)
         VALUES (?1, 'c', 'task', ?3, 'done')",
        "INSERT INTO tasks (id, title, parent_type, parent_id, status)
         VALUES (?2, 'gc', 'task', ?1, 'started')",
    ],
    // An archived child with an open grandchild: neither counts.
    &[
        "INSERT INTO tasks (id, title, parent_type, parent_id, status, archival)
         VALUES (?1, 'c', 'task', ?3, 'todo', 'archived')",
        "INSERT INTO tasks (id, title, parent_type, parent_id, status)
         VALUES (?2, 'gc', 'task', ?1, 'in_progress')",
    ],
    &[
        "INSERT INTO tasks (id, title, parent_type, parent_id, status, compound)
         VALUES (?1, 'c', 'task', ?3, 'todo', 1)",
        "INSERT INTO tasks (id, title, parent_type, parent_id, status)
         VALUES (?2, 'gc', 'task', ?1, 'done')",
    ],
    // A finished Asynchronous child, which has spawned its wait.
    &[
        "INSERT INTO tasks (id, title, parent_type, parent_id, status, asynchronous, done_at)
         VALUES (?1, 'c', 'task', ?3, 'done', 1, '2026-11-20T10:00:00')",
    ],
    &[
        "INSERT INTO tasks (id, title, parent_type, parent_id, status, delegate_kind, delegate_id)
       VALUES (?1, 'c', 'task', ?3, 'todo', 'person', '00000000-0000-7000-8000-000000000080')",
    ],
    // Children whose windows closed: one archived by it, one kept and overdue.
    &[
        "INSERT INTO tasks (id, title, parent_type, parent_id, status, time_scope_start_id,
                            time_scope_end_id, on_scope_exit)
         VALUES (?1, 'c', 'task', ?3, 'started', '{\"kind\":\"week\",\"date\":\"2026-11-01\"}',
                 '{\"kind\":\"week\",\"date\":\"2026-11-01\"}', 'archive')",
        "INSERT INTO tasks (id, title, parent_type, parent_id, status, time_scope_start_id,
                            time_scope_end_id, on_scope_exit)
         VALUES (?2, 'd', 'task', ?3, 'todo', '{\"kind\":\"week\",\"date\":\"2026-11-01\"}',
                 '{\"kind\":\"week\",\"date\":\"2026-11-01\"}', 'keep')",
    ],
    &[
        "INSERT INTO expectations (id, title, parent_type, parent_id, status)
       VALUES (?1, 'w', 'task', ?3, 'released')",
    ],
    // A question under a child, not directly beneath.
    &[
        "INSERT INTO tasks (id, title, parent_type, parent_id, status)
         VALUES (?1, 'c', 'task', ?3, 'on_agent')",
        "INSERT INTO expectations (id, title, parent_type, parent_id, agentic, agentic_question,
                                   status)
         VALUES (?2, 'q', 'task', ?1, 1, 1, 'pending')",
    ],
];

/// What can be over a Task: `?1` becomes its parent (`task` or `domain`), and whether that puts
/// the Task out of its own part's reach.
const OVER: [(&str, Shape, bool); 8] = [
    ("domain", &[], false),
    ("task", &["INSERT INTO tasks (id, title, parent_type, parent_id, status)
               VALUES (?1, 'p', 'domain', '00000000-0000-7000-8000-000000000090', 'todo')"], false),
    ("task", &["INSERT INTO tasks (id, title, parent_type, parent_id, status, compound)
               VALUES (?1, 'p', 'domain', '00000000-0000-7000-8000-000000000090', 'todo', 1)"], false),
    ("task", &["INSERT INTO tasks (id, title, parent_type, parent_id, status, time_scope_start_id,
                                  time_scope_end_id, on_scope_exit)
               VALUES (?1, 'p', 'domain', '00000000-0000-7000-8000-000000000090', 'todo',
                       '{\"kind\":\"week\",\"date\":\"2026-11-01\"}',
                       '{\"kind\":\"week\",\"date\":\"2026-11-01\"}', 'archive')"], false),
    ("task", &["INSERT INTO tasks (id, title, parent_type, parent_id, status, archival)
               VALUES (?1, 'p', 'domain', '00000000-0000-7000-8000-000000000090', 'todo',
                       'backlog')"], false),
    ("task", &["INSERT INTO tasks (id, title, parent_type, parent_id, status, archival)
               VALUES (?1, 'p', 'domain', '00000000-0000-7000-8000-000000000090', 'todo',
                       'archived')"], true),
    // An archived Project over a parent that a sibling keeps in progress.
    ("task", &[
        "INSERT INTO domains (id, title, subtype, status) VALUES (?2, 'x', 'project', 'archived')",
        "INSERT INTO tasks (id, title, parent_type, parent_id, status)
         VALUES (?1, 'p', 'domain', ?2, 'todo')",
    ], true),
    ("domain", &[
        "INSERT INTO domains (id, title, subtype, status) VALUES (?1, 'x', 'project', 'archived')",
    ], true),
];

async fn insert(pool: &DatabasePool, shape: Shape, first: i64, about: i64) {
    for statement in shape {
        sqlx::query(statement)
            .bind(tid(first))
            .bind(tid(first + 1))
            .bind(tid(about))
            .execute(pool)
            .await
            .expect("shape");
    }
}

/// Every shape of Task read from its own part of the board is read as the board reads it, and of
/// these shapes only something put away above sends one to the whole board.
#[tokio::test]
async fn a_task_reads_from_its_own_part_as_it_reads_from_the_board() {
    let pool = scratch_pool().await;
    let mut cases = Vec::new();
    let mut next = 1000;
    let mut fresh = || {
        next += 10;
        next
    };
    for status in ["todo", "started", "done", "agentic_todo", "on_agent"] {
        for (own, assignment) in TRAITS.iter().enumerate() {
            let flat = BENEATH.iter().enumerate().map(|(n, one)| (n, vec![*one]));
            let deep = DEEPER
                .iter()
                .enumerate()
                .map(|(n, many)| (BENEATH.len() + n, many.to_vec()));
            for (below, statements) in flat.chain(deep) {
                // Every trait meets the flat shapes; the deeper ones only need a plain Task and a
                // Compound one.
                if below >= BENEATH.len() && own > 1 {
                    continue;
                }
                let id = fresh();
                task(&pool, id, ("domain", 90), status, "").await;
                sqlx::query(&format!("UPDATE tasks SET {assignment} WHERE id = ?"))
                    .bind(tid(id))
                    .execute(&pool)
                    .await
                    .expect("trait");
                for statement in statements.iter().filter(|one| !one.is_empty()) {
                    let query = sqlx::query(statement);
                    let query = if below < BENEATH.len() {
                        query.bind(tid(id + 1)).bind(tid(id))
                    } else {
                        query.bind(tid(id + 1)).bind(tid(id + 2)).bind(tid(id))
                    };
                    query.execute(&pool).await.expect("beneath");
                }
                cases.push((id, format!("{status}, trait {own}, beneath {below}"), false));
            }
        }
    }
    for (over, (parent_type, shape, out_of_reach)) in OVER.iter().enumerate() {
        for status in ["todo", "on_agent"] {
            let id = fresh();
            insert(&pool, shape, id + 1, id).await;
            let parent = if shape.is_empty() { 90 } else { id + 1 };
            task(&pool, id, (parent_type, parent), status, "").await;
            // An open child that is not in progress, so that an archive from above reaches it.
            task(&pool, id + 3, ("task", id), "todo", "").await;
            cases.push((id, format!("{status}, over {over}"), *out_of_reach));
        }
    }
    let factory = SessionFactory::new(pool);
    let mut db = factory.begin().await.expect("session");
    let board = crate::mindmap::load(&mut db, now()).await.expect("board");
    for (row, case, excluded) in cases {
        let read = reads_alike(&mut db, &board, tid(row), &case).await;
        assert_eq!(read, !excluded, "{case}: read from its own part");
    }
}

/// The corpus with a Habit and an added child of one: each is left to the whole board for its
/// stated reason, and the rest are read alike.
#[tokio::test]
async fn a_habit_beneath_or_an_occurrence_above_is_left_to_the_board() {
    use crate::tasks::rules::subtree::Unreadable;

    let (factory, tasks) = seeded().await;
    let mut db = factory.begin().await.expect("session");
    let board = crate::mindmap::load(&mut db, now()).await.expect("board");
    for (row, _) in tasks {
        reads_alike(&mut db, &board, row, &row.to_string()).await;
    }
    assert_eq!(unreadable(&mut db, tid(5)).await, None);
    assert_eq!(
        unreadable(&mut db, tid(13)).await,
        Some(Unreadable::HabitBeneath)
    );
    assert_eq!(
        unreadable(&mut db, tid(18)).await,
        Some(Unreadable::HungOnOccurrence)
    );
    assert_eq!(
        unreadable(&mut db, tid(777)).await,
        Some(Unreadable::NotStored)
    );
}

/// Every stored Task of a real database, read both ways. Prints counts only.
///
/// `ARLESH_BENCH_DB=/path/to/copy.db cargo test -p arlesh-core --lib every_stored_task -- --ignored
/// --nocapture`
#[tokio::test]
#[ignore = "needs ARLESH_BENCH_DB, a copy of a database"]
async fn every_stored_task_of_a_database_reads_alike() {
    let path = std::env::var("ARLESH_BENCH_DB").expect("ARLESH_BENCH_DB names a copy");
    let factory = crate::database::open::open(
        std::path::Path::new(&path),
        crate::database::open::OpenMode::Write {
            client: "agreement".parse().expect("a client name"),
            force: false,
        },
    )
    .await
    .expect("the copy opens");
    let now = chrono::Local::now().naive_local();
    let mut db = factory.begin().await.expect("session");
    let board = crate::mindmap::load(&mut db, now).await.expect("board");
    let tasks = db.tasks().list().await.expect("tasks");
    let mut counts = std::collections::BTreeMap::<String, (usize, usize)>::new();
    let mut differing = 0;
    for task in &tasks {
        let row = task.id.stored().expect("a stored row");
        let id = task.id.clone();
        let open = usize::from(!task.status.is_done() && task.archival.as_str() == "live");
        let how = if stored_leaf(&mut db, &id).await.expect("leaf").is_some() {
            "leaf".to_owned()
        } else if let Some(reason) = unreadable(&mut db, row).await {
            format!("whole board: {reason:?}")
        } else {
            "own part".to_owned()
        };
        let entry = counts.entry(how).or_default();
        entry.0 += 1;
        entry.1 += open;
        if let Some(own) = own_part(&mut db, &id, now).await.expect("own part") {
            let closing =
                |load: &MindmapLoad| require_closed_in(load, &id).map_err(|e| e.to_string());
            if served_in(&own, &id) != served_in(&board, &id) || closing(&own) != closing(&board) {
                differing += 1;
            }
        }
    }
    println!(
        "{} stored tasks, (all, open and live) by reading:",
        tasks.len()
    );
    for (how, (all, open)) in counts {
        println!("  {how}: {all}, {open}");
    }
    println!("differing between the two readings: {differing}");
    assert_eq!(differing, 0);
}
