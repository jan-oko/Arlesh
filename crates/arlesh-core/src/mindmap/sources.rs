//! What a board load reads, gathered in one place: every stored row, every list the payload
//! carries, and what each Habit's rows are drawn from.
//!
//! A gather and nothing else; [`super::rules::derive_board`] derives the board from it (ADR 0010).

use crate::nodes::id::RowId;
use std::collections::HashMap;

use crate::{
    block_reasons::model::BlockReason,
    database::session::{Db, Transactional},
    domains::model::Domain,
    error::AppError,
    flows::{
        error::FlowError,
        model::{
            Flow, FlowCommitment, FlowDependency, FlowExpectation, FlowGoal, FlowItemCycle,
            FlowTask, TargetRef,
        },
        occurrences::{FlowLists, HabitShared, HabitSource},
    },
    nodes::{board::StoredBoard, relations::DerivedEdge},
    tasks::model::TaskDependencyEdge,
};

/// Everything a board load is derived from.
pub struct BoardSources {
    /// Every Domain, Project, Aspect and Tag.
    pub domains: Vec<Domain>,
    /// The stored rows and what their rules need beside them.
    pub stored: StoredBoard,
    /// Every Flow.
    pub flows: Vec<Flow>,
    /// Every Flow's goal items.
    pub flow_goals: Vec<FlowGoal>,
    /// Every Flow's task items.
    pub flow_tasks: Vec<FlowTask>,
    /// Every Flow's Commitment items.
    pub flow_commitments: Vec<FlowCommitment>,
    /// Every Flow's wait items.
    pub flow_expectations: Vec<FlowExpectation>,
    /// Every flow item's cycle pairs.
    pub flow_cycles: Vec<FlowItemCycle>,
    /// Every Flow's template edges.
    pub flow_dependencies: Vec<FlowDependency>,
    /// Every stored block reason.
    pub block_reasons: Vec<BlockReason>,
    /// Every stored dependency edge.
    pub task_dependencies: Vec<TaskDependencyEdge>,
    /// Every node a started Flow materialised.
    pub flow_instance_nodes: Vec<TargetRef>,
    /// What each Habit's rows are drawn from, by Flow id — or why it could not be read.
    pub habits: HashMap<RowId, Result<HabitSource, FlowError>>,
    /// Every dependency edge recorded against a derived node.
    pub derived_edges: Vec<DerivedEdge>,
}

impl BoardSources {
    /// The sources of stored rows alone: no Flow, no Habit, and nothing recorded against a derived
    /// node. What a Task's own part of the board is derived from
    /// ([`crate::tasks::rules::subtree`]).
    pub fn of_stored(domains: Vec<Domain>, stored: StoredBoard) -> Self {
        Self {
            domains,
            stored,
            flows: Vec::new(),
            flow_goals: Vec::new(),
            flow_tasks: Vec::new(),
            flow_commitments: Vec::new(),
            flow_expectations: Vec::new(),
            flow_cycles: Vec::new(),
            flow_dependencies: Vec::new(),
            block_reasons: Vec::new(),
            task_dependencies: Vec::new(),
            flow_instance_nodes: Vec::new(),
            habits: HashMap::new(),
            derived_edges: Vec::new(),
        }
    }

    /// Reads everything a board load is derived from, in one transaction so that every read sees
    /// one consistent board. A Habit whose sources cannot be read is recorded as failed rather than
    /// failing the read.
    pub async fn read(db: &mut Db<Transactional>) -> Result<Self, AppError> {
        let domains = db.domains().list(None).await?;
        let stored = StoredBoard::read(db).await?;
        let flows = db.flows().list().await?;
        let flow_goals = db.flows().list_all_goals().await?;
        let flow_tasks = db.flows().list_all_tasks().await?;
        let flow_commitments = db.flows().list_commitment_items(None).await?;
        let flow_expectations = db.flows().list_expectation_items(None).await?;
        let flow_cycles = db.flows().list_all_cycles().await?;
        let flow_dependencies = db.flows().list_all_dependencies().await?;
        let mut habits = HashMap::new();
        let shared = HabitShared::read(
            db,
            FlowLists {
                goals: &flow_goals,
                tasks: &flow_tasks,
                commitments: &flow_commitments,
                expectations: &flow_expectations,
                cycles: &flow_cycles,
                dependencies: &flow_dependencies,
            },
        )
        .await?;
        for flow in flows.iter().filter(|flow| flow.is_habit) {
            habits.insert(flow.id, HabitSource::read_shared(db, flow, &shared).await);
        }
        drop(shared);
        Ok(Self {
            domains,
            stored,
            flow_goals,
            flow_tasks,
            flow_commitments,
            flow_expectations,
            flow_cycles,
            flow_dependencies,
            block_reasons: db.block_reasons().list_all().await?,
            task_dependencies: db.tasks().list_all_dependencies().await?,
            flow_instance_nodes: db.flows().list_instance_node_refs().await?,
            derived_edges: db.relations().dependencies().await?,
            flows,
            habits,
        })
    }
}
