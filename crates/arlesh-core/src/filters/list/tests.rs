//! Flat rows: the ancestor walks that stand in for a tree the list does not have.

use super::*;
use crate::filters::{
    model::{NodeFacts, OverrideMode},
    tree::FactNode,
};
use crate::tasks::{lifecycle::Timing, model::Verdict};

fn task(id: &str, status: &str) -> NodeFacts {
    let mut facts = NodeFacts::new(id, crate::filters::model::NodeKind::Task);
    facts.status = Some(status.to_string());
    facts
}

fn rows_of(root: &FactNode, filter: &BoardFilter) -> Vec<String> {
    flatten(root, NodeKind::Task)
        .into_iter()
        .filter(|row| passes_row(row.as_row(), filter))
        .map(|row| row.node.id)
        .collect()
}

#[test]
fn the_frame_is_neither_a_row_nor_an_ancestor() {
    let root = FactNode::with_children(
        task("task-frame", "todo"),
        vec![FactNode::leaf(task("task-1", "todo"))],
    );
    let rows = flatten(&root, NodeKind::Task);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].node.id, "task-1");
    assert!(rows[0].ancestors.is_empty());
}

#[test]
fn a_shelved_project_above_a_row_takes_the_row_with_it() {
    let mut frozen = NodeFacts::new("domain-1", NodeKind::Project);
    frozen.status = Some("frozen".to_string());
    let root = FactNode::with_children(
        NodeFacts::new("root", NodeKind::Aspect),
        vec![FactNode::with_children(
            frozen,
            vec![FactNode::leaf(task("task-1", "todo"))],
        )],
    );
    assert!(rows_of(&root, &BoardFilter::preset(Preset::Plan)).is_empty());
    assert_eq!(
        rows_of(&root, &BoardFilter::preset(Preset::All)),
        ["task-1"]
    );
}

#[test]
fn a_backlogged_ancestor_takes_the_row_with_it_and_backlog_brings_it_back() {
    let mut set_aside = task("task-1", "todo");
    set_aside.backlogged = true;
    let root = FactNode::with_children(
        NodeFacts::new("root", NodeKind::Aspect),
        vec![FactNode::with_children(
            set_aside,
            vec![FactNode::leaf(task("task-2", "todo"))],
        )],
    );
    assert!(rows_of(&root, &BoardFilter::preset(Preset::Plan)).is_empty());
    assert_eq!(
        rows_of(&root, &BoardFilter::preset(Preset::Backlog)),
        ["task-1", "task-2"]
    );
}

#[test]
fn a_blocked_ancestor_takes_the_row_out_of_start() {
    let mut blocked = task("task-1", "todo");
    blocked.is_blocked = true;
    let root = FactNode::with_children(
        NodeFacts::new("root", NodeKind::Aspect),
        vec![FactNode::with_children(
            blocked,
            vec![FactNode::leaf(task("task-2", "todo"))],
        )],
    );
    assert!(rows_of(&root, &BoardFilter::preset(Preset::Start)).is_empty());
}

#[test]
fn a_blocked_ancestor_lets_its_child_dependency_and_its_subtree_through_under_start() {
    let mut blocked = task("task-1", "todo");
    blocked.is_blocked = true;
    blocked.blocking_dependencies = vec!["task-2".to_string()];
    let root = FactNode::with_children(
        NodeFacts::new("root", NodeKind::Aspect),
        vec![FactNode::with_children(
            blocked,
            vec![
                FactNode::with_children(
                    task("task-2", "todo"),
                    vec![FactNode::leaf(task("task-4", "todo"))],
                ),
                FactNode::leaf(task("task-3", "todo")),
            ],
        )],
    );
    assert_eq!(
        rows_of(&root, &BoardFilter::preset(Preset::Start)),
        ["task-2", "task-4"]
    );
}

#[test]
fn an_unopened_occurrence_above_a_row_takes_the_row_with_it() {
    let mut unopened = task("task-1", "todo");
    unopened.is_habit_occurrence = true;
    unopened.timing = Some(Timing::Pending);
    let root = FactNode::with_children(
        NodeFacts::new("root", NodeKind::Aspect),
        vec![FactNode::with_children(
            unopened,
            vec![FactNode::leaf(task("task-2", "todo"))],
        )],
    );
    assert!(rows_of(&root, &BoardFilter::preset(Preset::Plan)).is_empty());
    assert_eq!(
        rows_of(&root, &BoardFilter::preset(Preset::All)),
        ["task-1", "task-2"]
    );
}

#[test]
fn start_drops_a_check_task_whose_wait_has_not_begun_and_keeps_the_rest() {
    let mut wait = NodeFacts::new("expectation-1", NodeKind::Expectation);
    wait.status = Some("pending".to_string());
    wait.has_check = true;
    wait.timing = Some(Timing::Pending);
    let mut check = task("task-check", "todo");
    check.timing = Some(Timing::Active);
    let root = FactNode::with_children(
        NodeFacts::new("root", NodeKind::Aspect),
        vec![FactNode::with_children(wait, vec![FactNode::leaf(check)])],
    );
    assert!(rows_of(&root, &BoardFilter::preset(Preset::Start)).is_empty());
    assert_eq!(
        rows_of(&root, &BoardFilter::preset(Preset::Plan)),
        ["task-check"],
        "the check is still due: only Start hides it"
    );
}

#[test]
fn start_drops_a_row_whose_window_has_not_begun_but_not_its_child_whose_window_has() {
    let mut ahead = task("task-ahead", "todo");
    ahead.timing = Some(Timing::Pending);
    let mut inherits = task("task-inherits", "todo");
    inherits.timing = Some(Timing::Pending);
    let mut own_now = task("task-own-now", "todo");
    own_now.timing = Some(Timing::Active);
    let root = FactNode::with_children(
        NodeFacts::new("root", NodeKind::Aspect),
        vec![FactNode::with_children(
            ahead,
            vec![FactNode::leaf(inherits), FactNode::leaf(own_now)],
        )],
    );
    assert_eq!(
        rows_of(&root, &BoardFilter::preset(Preset::Start)),
        ["task-own-now"]
    );
}

#[test]
fn a_private_ancestor_hides_a_row_that_is_not_itself_private() {
    let mut private = NodeFacts::new("domain-1", NodeKind::Domain);
    private.is_private = true;
    let root = FactNode::with_children(
        NodeFacts::new("root", NodeKind::Aspect),
        vec![FactNode::with_children(
            private,
            vec![FactNode::leaf(task("task-1", "todo"))],
        )],
    );
    assert!(rows_of(&root, &BoardFilter::default()).is_empty());
    assert_eq!(
        rows_of(
            &root,
            &BoardFilter {
                private_mode: true,
                ..BoardFilter::default()
            }
        ),
        ["task-1"]
    );
}

#[test]
fn unblock_keeps_the_blocked_rows_and_only_those() {
    let mut blocked = task("task-1", "todo");
    blocked.is_blocked = true;
    let root = FactNode::with_children(
        NodeFacts::new("root", NodeKind::Aspect),
        vec![
            FactNode::leaf(blocked),
            FactNode::leaf(task("task-2", "todo")),
        ],
    );
    let filter = BoardFilter {
        unblock: true,
        ..BoardFilter::preset(Preset::All)
    };
    assert_eq!(rows_of(&root, &filter), ["task-1"]);
}

#[test]
fn unblock_over_start_still_shows_every_blocked_row() {
    // Start hard-hides a blocked node together with its subtree — exactly the set Unblock exists
    // to show — so Unblock neutralises the preset. The subtree comes back with it, and only the
    // blocked row is kept.
    let mut blocked = task("task-1", "todo");
    blocked.is_blocked = true;
    let root = FactNode::with_children(
        NodeFacts::new("root", NodeKind::Aspect),
        vec![FactNode::with_children(
            blocked,
            vec![FactNode::leaf(task("task-2", "todo"))],
        )],
    );
    let filter = BoardFilter {
        unblock: true,
        ..BoardFilter::preset(Preset::Start)
    };
    assert_eq!(rows_of(&root, &filter), ["task-1"]);
}

fn agentic_task(id: &str, status: &str) -> NodeFacts {
    let mut facts = task(id, status);
    facts.agentic = true;
    facts
}

#[test]
fn review_keeps_the_review_tasks_whatever_start_would_hide_and_no_child_that_is_not_in_review() {
    let mut blocked = agentic_task("task-blocked", "review");
    blocked.is_blocked = true;
    let mut set_aside = agentic_task("task-aside", "review");
    set_aside.backlogged = true;
    let mut archived = agentic_task("task-archived", "review");
    archived.archived = true;
    let root = FactNode::with_children(
        NodeFacts::new("root", NodeKind::Aspect),
        vec![
            FactNode::leaf(blocked),
            FactNode::leaf(set_aside),
            FactNode::leaf(archived),
            FactNode::leaf(agentic_task("task-onagent", "on_agent")),
            FactNode::with_children(
                task("task-plain-parent", "todo"),
                vec![FactNode::leaf(agentic_task("task-nested", "review"))],
            ),
            FactNode::with_children(
                agentic_task("task-parent", "review"),
                vec![FactNode::leaf(task("task-child", "todo"))],
            ),
        ],
    );
    let filter = BoardFilter {
        review: true,
        ..BoardFilter::preset(Preset::Start)
    };
    assert_eq!(
        rows_of(&root, &filter),
        ["task-blocked", "task-aside", "task-nested", "task-parent"]
    );
    let including = BoardFilter {
        archived: OverrideMode::Include,
        ..filter
    };
    assert!(rows_of(&root, &including).contains(&"task-archived".to_string()));
}

#[test]
fn on_agent_keeps_the_on_agent_tasks_whatever_start_would_hide_and_review_outranks_it() {
    let mut blocked = agentic_task("task-blocked", "on_agent");
    blocked.is_blocked = true;
    let mut set_aside = agentic_task("task-aside", "on_agent");
    set_aside.backlogged = true;
    let mut archived = agentic_task("task-archived", "on_agent");
    archived.archived = true;
    let root = FactNode::with_children(
        NodeFacts::new("root", NodeKind::Aspect),
        vec![
            FactNode::leaf(blocked),
            FactNode::leaf(set_aside),
            FactNode::leaf(archived),
            FactNode::leaf(agentic_task("task-review", "review")),
        ],
    );
    let filter = BoardFilter {
        on_agent: true,
        ..BoardFilter::preset(Preset::Start)
    };
    assert_eq!(rows_of(&root, &filter), ["task-blocked", "task-aside"]);
    let including = BoardFilter {
        archived: OverrideMode::Include,
        ..filter.clone()
    };
    assert!(rows_of(&root, &including).contains(&"task-archived".to_string()));
    let both = BoardFilter {
        review: true,
        ..filter
    };
    assert_eq!(rows_of(&root, &both), ["task-review"]);
}

#[test]
fn review_empties_the_commitments_and_the_expectations() {
    let root = FactNode::with_children(
        NodeFacts::new("root", NodeKind::Aspect),
        vec![FactNode::leaf(commitment(
            "commitment-1",
            Verdict::Unresolved,
            Timing::Active,
        ))],
    );
    let filter = BoardFilter {
        review: true,
        ..BoardFilter::preset(Preset::Start)
    };
    assert!(commitment_rows(&root, &filter).is_empty());
    let plain = BoardFilter::preset(Preset::All);
    assert!(!expectation_rows(&waits(), &plain).is_empty());
    assert!(expectation_rows(&waits(), &filter).is_empty());
}

fn commitment(id: &str, verdict: Verdict, timing: Timing) -> NodeFacts {
    let mut facts = NodeFacts::new(id, NodeKind::Commitment);
    facts.verdict = Some(verdict);
    facts.timing = Some(timing);
    facts
}

fn commitment_rows(root: &FactNode, filter: &BoardFilter) -> Vec<String> {
    flatten(root, NodeKind::Commitment)
        .into_iter()
        .filter(|row| passes_commitment_row(row.as_row(), filter))
        .map(|row| row.node.id)
        .collect()
}

#[test]
fn the_commitments_band_answers_the_commitment_rules() {
    let root = FactNode::with_children(
        NodeFacts::new("root", NodeKind::Aspect),
        vec![
            FactNode::leaf(commitment(
                "commitment-1",
                Verdict::Unresolved,
                Timing::Active,
            )),
            FactNode::leaf(commitment("commitment-2", Verdict::Kept, Timing::Active)),
            FactNode::leaf(commitment("commitment-3", Verdict::Broken, Timing::Active)),
        ],
    );
    assert_eq!(
        commitment_rows(&root, &BoardFilter::preset(Preset::All)),
        ["commitment-1", "commitment-2", "commitment-3"]
    );
    assert_eq!(
        commitment_rows(&root, &BoardFilter::preset(Preset::Plan)),
        ["commitment-1"]
    );
    assert_eq!(
        commitment_rows(&root, &BoardFilter::preset(Preset::Do)),
        ["commitment-1"]
    );
}

#[test]
fn unblock_and_backlog_both_empty_the_commitments_band() {
    let root = FactNode::with_children(
        NodeFacts::new("root", NodeKind::Aspect),
        vec![FactNode::leaf(commitment(
            "commitment-1",
            Verdict::Unresolved,
            Timing::Active,
        ))],
    );
    assert!(commitment_rows(&root, &BoardFilter::preset(Preset::Backlog)).is_empty());
    assert!(commitment_rows(
        &root,
        &BoardFilter {
            unblock: true,
            ..BoardFilter::preset(Preset::All)
        }
    )
    .is_empty());
}

#[test]
fn a_shelved_project_above_the_band_empties_it_too() {
    let mut frozen = NodeFacts::new("domain-1", NodeKind::Project);
    frozen.status = Some("frozen".to_string());
    let root = FactNode::with_children(
        NodeFacts::new("root", NodeKind::Aspect),
        vec![FactNode::with_children(
            frozen,
            vec![FactNode::leaf(commitment(
                "commitment-1",
                Verdict::Unresolved,
                Timing::Active,
            ))],
        )],
    );
    assert!(commitment_rows(&root, &BoardFilter::preset(Preset::Plan)).is_empty());
}

#[test]
fn the_archived_pill_on_include_reaches_a_commitment_too() {
    let mut archived = commitment("commitment-1", Verdict::Kept, Timing::Lapsed);
    archived.archived = true;
    let root = FactNode::with_children(
        NodeFacts::new("root", NodeKind::Aspect),
        vec![FactNode::leaf(archived)],
    );
    assert!(commitment_rows(&root, &BoardFilter::preset(Preset::Plan)).is_empty());
    assert_eq!(
        commitment_rows(
            &root,
            &BoardFilter {
                archived: OverrideMode::Include,
                ..BoardFilter::preset(Preset::Plan)
            }
        ),
        ["commitment-1"]
    );
}

#[test]
fn an_unopened_occurrence_above_the_band_empties_it_too() {
    // `docs/spec/habits.md`: an unopened occurrence hides together with its own subtree, and the
    // band answers that rule like every other surface — the walk is the task rows' own.
    let mut unopened = NodeFacts::new("goal-occurrence", NodeKind::Goal);
    unopened.is_habit_occurrence = true;
    unopened.timing = Some(Timing::Pending);
    let root = FactNode::with_children(
        NodeFacts::new("root", NodeKind::Aspect),
        vec![FactNode::with_children(
            unopened,
            vec![FactNode::leaf(commitment(
                "commitment-1",
                Verdict::Unresolved,
                Timing::Active,
            ))],
        )],
    );
    // All is the one preset that shows the occurrence, so it is the one that keeps the commitment.
    assert_eq!(
        commitment_rows(&root, &BoardFilter::preset(Preset::All)),
        ["commitment-1"]
    );
    assert!(commitment_rows(&root, &BoardFilter::preset(Preset::Plan)).is_empty());
    assert!(commitment_rows(&root, &BoardFilter::preset(Preset::Do)).is_empty());
}

fn expectation(id: &str, status: &str) -> NodeFacts {
    let mut facts = NodeFacts::new(id, NodeKind::Expectation);
    facts.status = Some(status.to_string());
    facts
}

fn expectation_rows(root: &FactNode, filter: &BoardFilter) -> Vec<String> {
    flatten(root, NodeKind::Expectation)
        .into_iter()
        .filter(|row| passes_expectation_row(row.as_row(), filter))
        .map(|row| row.node.id)
        .collect()
}

fn waits() -> FactNode {
    let mut checked = expectation("expectation-2", "pending");
    checked.has_check = true;
    let mut private = expectation("expectation-4", "pending");
    private.is_private = true;
    FactNode::with_children(
        NodeFacts::new("root", NodeKind::Aspect),
        vec![
            FactNode::leaf(expectation("expectation-1", "pending")),
            FactNode::leaf(checked),
            FactNode::leaf(expectation("expectation-3", "released")),
            FactNode::leaf(private),
            FactNode::leaf(task("task-1", "todo")),
        ],
    )
}

#[test]
fn the_expectations_option_shows_pending_waits_and_nothing_else() {
    let filter = BoardFilter {
        expectations: true,
        ..BoardFilter::preset(Preset::Start)
    };
    assert_eq!(
        expectation_rows(&waits(), &filter),
        ["expectation-1", "expectation-2"]
    );
    assert!(rows_of(&waits(), &filter).is_empty());
    let private = BoardFilter {
        private_mode: true,
        ..filter
    };
    assert_eq!(
        expectation_rows(&waits(), &private),
        ["expectation-1", "expectation-2", "expectation-4"]
    );
}

#[test]
fn expectation_rows_answer_the_preset_and_unblock_empties_them() {
    assert_eq!(
        expectation_rows(&waits(), &BoardFilter::preset(Preset::Start)),
        ["expectation-1", "expectation-2"],
        "by default Start shows a checked wait too"
    );
    let hiding = BoardFilter {
        start_hides_checked_waits: true,
        ..BoardFilter::preset(Preset::Start)
    };
    assert_eq!(expectation_rows(&waits(), &hiding), ["expectation-1"]);
    assert_eq!(
        expectation_rows(&waits(), &BoardFilter::preset(Preset::All)),
        ["expectation-1", "expectation-2", "expectation-3"]
    );
    let unblock = BoardFilter {
        unblock: true,
        ..BoardFilter::preset(Preset::All)
    };
    assert!(expectation_rows(&waits(), &unblock).is_empty());
    let expectations = BoardFilter {
        expectations: true,
        ..BoardFilter::preset(Preset::All)
    };
    assert!(commitment_rows(&waits(), &expectations).is_empty());
}

#[test]
fn a_waits_row_under_a_shelved_project_goes_with_it() {
    let mut frozen = NodeFacts::new("domain-1", NodeKind::Project);
    frozen.status = Some("frozen".to_string());
    let root = FactNode::with_children(
        NodeFacts::new("root", NodeKind::Aspect),
        vec![FactNode::with_children(
            frozen,
            vec![FactNode::leaf(expectation("expectation-1", "pending"))],
        )],
    );
    assert!(expectation_rows(&root, &BoardFilter::preset(Preset::Plan)).is_empty());
}
