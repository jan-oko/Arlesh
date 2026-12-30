//! Which Tasks are mirrored.

use super::*;
use crate::{
    nodes::{id::tid, origin::Origin},
    tasks::{
        lifecycle::{Archival, ItemLifecycle, Timing},
        model::TaskArchival,
    },
};

fn task(id: i64, status: Status) -> Task {
    Task {
        id: tid(id).into(),
        title: "Ship".into(),
        parent_type: "project".into(),
        parent_id: tid(1).into(),
        status,
        delegate_to: None,
        agentic: None,
        asynchronous: false,
        compound: false,
        async_template: None,
        agentic_brief: None,
        time_scope: None,
        on_scope_exit: None,
        plan: None,
        due_scope: None,
        archival: TaskArchival::Live,
        tag_ids: Vec::new(),
        position: id,
        is_private: false,
        origin: Origin::Manual,
    }
}

fn keys(load: &MindmapLoad) -> Vec<String> {
    in_progress(load)
        .into_iter()
        .map(|event| event.key)
        .collect()
}

#[test]
fn in_progress_and_doing_are_mirrored_and_nothing_else() {
    let load = MindmapLoad {
        tasks: vec![
            task(2, Status::Ordinary(TaskStatus::InProgress)),
            task(3, Status::Agentic(AgenticStatus::Doing)),
            task(4, Status::Ordinary(TaskStatus::Started)),
            task(5, Status::Agentic(AgenticStatus::OnAgent)),
            task(6, Status::Ordinary(TaskStatus::Done)),
        ],
        ..MindmapLoad::default()
    };

    assert_eq!(
        keys(&load),
        [
            format!("progress:{}", tid(2)),
            format!("progress:{}", tid(3))
        ]
    );
}

#[test]
fn a_derived_or_archived_one_is_left_out() {
    let mut compound = task(2, Status::Ordinary(TaskStatus::InProgress));
    compound.compound = true;
    let load = MindmapLoad {
        tasks: vec![
            compound,
            task(3, Status::Ordinary(TaskStatus::InProgress)),
            task(4, Status::Ordinary(TaskStatus::InProgress)),
        ],
        derived_in_progress: vec![tid(3).into()],
        lifecycles: vec![ItemLifecycle {
            node_type: "task".into(),
            node_id: tid(4).into(),
            timing: Timing::Lapsed,
            resolution: None,
            overdue: false,
            verdict: None,
            archival: Archival::Archived,
            archival_conflict: false,
            plan_timing: None,
        }],
        ..MindmapLoad::default()
    };

    assert!(keys(&load).is_empty());
}

fn beneath(id: i64, parent: i64, status: Status) -> Task {
    Task {
        parent_type: "task".into(),
        parent_id: tid(parent).into(),
        ..task(id, status)
    }
}

#[test]
fn a_parent_of_a_sub_task_in_progress_gives_way_to_it() {
    let working = Status::Ordinary(TaskStatus::InProgress);
    let load = MindmapLoad {
        tasks: vec![
            task(2, working),
            beneath(3, 2, Status::Ordinary(TaskStatus::Todo)),
            beneath(4, 3, Status::Agentic(AgenticStatus::Doing)),
        ],
        ..MindmapLoad::default()
    };

    assert_eq!(keys(&load), [format!("progress:{}", tid(4))]);
}

#[test]
fn one_with_no_button_to_press_is_not_shown() {
    let load = MindmapLoad {
        tasks: vec![task(2, Status::Ordinary(TaskStatus::InProgress))],
        block_reasons: vec![crate::block_reasons::model::BlockReason {
            owner_type: "task".into(),
            owner_id: tid(2).into(),
            reason: "Waiting for parts".into(),
            position: 0,
            derived: None,
            until: None,
        }],
        ..MindmapLoad::default()
    };

    assert!(keys(&load).is_empty());
}
