//! The status presets, replayed from the shared conformance corpus.
//!
//! `conformance/preset-filters.json` at the repository root is the specification written as data:
//! a board, a filter, and the nodes each surface keeps. This runs every case through
//! [`arlesh_lib::filters`]; `src/utils/preset-conformance.test.ts` runs the same cases through the
//! frontend's own predicates. Neither side generates the file, so a rule changed in one language
//! and not the other turns the other language red on the case it broke.
//!
//! This is the whole point of the port. The frontend cannot call into Rust on its filter path —
//! it is synchronous and runs per render — so "one definition" has to mean one *specification*
//! both evaluators are held to, rather than one call stack.

use arlesh_lib::nodes::id::RowId;
use std::collections::{BTreeSet, HashMap};

use arlesh_lib::{
    filters::{
        list,
        model::{
            BoardFilter, ListPills, NodeKind, OverrideMode, Pill, Preset, RowKind, ScopeMatch,
            TagFilter, TagMode,
        },
        tree::{self, FactNode},
    },
    scopes::key::ScopeKey,
};
use serde::Deserialize;

const CORPUS: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../conformance/preset-filters.json"
));

#[derive(Debug, Deserialize)]
struct Corpus {
    cases: Vec<Case>,
    boards: HashMap<String, FactNode>,
}

#[derive(Debug, Deserialize)]
struct Case {
    name: String,
    /// The specification sentence the case comes from. Read by whoever is looking at a failure,
    /// which is exactly when it earns its place.
    #[allow(dead_code)]
    spec: String,
    filter: CorpusFilter,
    board: String,
    mindmap: Vec<String>,
    list: Vec<String>,
    commitments: Vec<String>,
    /// The Expectation rows the List View keeps. Omitted on a board with no Expectations, where it
    /// could only ever be empty.
    #[serde(default)]
    expectations: Vec<String>,
}

/// A corpus filter. Spelled the way the frontend spells its own filter state, and converted here,
/// so that the file reads as one vocabulary rather than two.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CorpusFilter {
    preset: Preset,
    #[serde(default)]
    unblock: bool,
    #[serde(default)]
    expectations: bool,
    #[serde(default)]
    review: bool,
    #[serde(default)]
    on_agent: bool,
    #[serde(default = "yes")]
    include_flows: bool,
    #[serde(default)]
    tags: Vec<CorpusTag>,
    #[serde(default = "yes")]
    show_info: bool,
    #[serde(default = "yes")]
    show_flow: bool,
    #[serde(default)]
    private_mode: bool,
    #[serde(default)]
    archived: OverrideMode,
    #[serde(default)]
    backlog: OverrideMode,
    #[serde(default)]
    delegated: OverrideMode,
    #[serde(default)]
    plan_scope: Option<ScopeKey>,
    #[serde(default)]
    scope_match: ScopeMatch,
    #[serde(default)]
    start_hides_checked_waits: bool,
    #[serde(default = "yes")]
    start_shows_started: bool,
    #[serde(default)]
    do_shows_started: bool,
    #[serde(default)]
    show_on_agent: bool,
    /// The List View's kind selector; every kind when omitted.
    #[serde(default)]
    kinds: Option<Vec<RowKind>>,
    #[serde(default)]
    pills: CorpusPills,
}

/// The List View's pills, one list per dimension, spelled as the frontend stores them.
#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct CorpusPills {
    antecedent: Vec<Pill>,
    dependency: Vec<Pill>,
    task_status: Vec<Pill>,
    goal_status: Vec<Pill>,
    project_status: Vec<Pill>,
    verdict: Vec<Pill>,
    scope_state: Vec<Pill>,
    blocked: Vec<Pill>,
    agentic: Vec<Pill>,
    asynchronous: Vec<Pill>,
    private: Vec<Pill>,
}

impl From<&CorpusPills> for ListPills {
    fn from(pills: &CorpusPills) -> Self {
        Self {
            antecedent: pills.antecedent.clone(),
            dependency: pills.dependency.clone(),
            task_status: pills.task_status.clone(),
            goal_status: pills.goal_status.clone(),
            project_status: pills.project_status.clone(),
            verdict: pills.verdict.clone(),
            scope_state: pills.scope_state.clone(),
            blocked: pills.blocked.clone(),
            agentic: pills.agentic.clone(),
            asynchronous: pills.asynchronous.clone(),
            private: pills.private.clone(),
        }
    }
}

fn yes() -> bool {
    true
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CorpusTag {
    tag_id: RowId,
    mode: TagMode,
}

impl From<&CorpusFilter> for BoardFilter {
    fn from(filter: &CorpusFilter) -> Self {
        Self {
            preset: filter.preset,
            unblock: filter.unblock,
            expectations: filter.expectations,
            review: filter.review,
            on_agent: filter.on_agent,
            include_flows: filter.include_flows,
            tags: filter
                .tags
                .iter()
                .map(|tag| TagFilter {
                    tag_id: tag.tag_id,
                    mode: tag.mode,
                })
                .collect(),
            show_info: filter.show_info,
            show_flow: filter.show_flow,
            private_mode: filter.private_mode,
            archived: filter.archived,
            backlog: filter.backlog,
            delegated: filter.delegated,
            plan_scope: filter.plan_scope,
            scope_match: filter.scope_match,
            start_hides_checked_waits: filter.start_hides_checked_waits,
            start_shows_started: filter.start_shows_started,
            do_shows_started: filter.do_shows_started,
            show_on_agent: filter.show_on_agent,
            // The Zen View's own pill: no preset reads it.
            show_review: false,
            kinds: filter
                .kinds
                .clone()
                .unwrap_or_else(|| RowKind::ALL.to_vec()),
            pills: ListPills::from(&filter.pills),
        }
    }
}

/// Fills in `has_todo_child` from the board itself.
///
/// The corpus never states it: it is a fact *about a node's children*, so writing it beside them
/// would let a board say one thing and mean another, and both evaluators would then be agreeing
/// about a fiction.
fn derive_todo_children(node: &mut FactNode) {
    node.facts.has_todo_child = node.children.iter().any(|child| {
        child.facts.kind == NodeKind::Task && child.facts.status.as_deref() == Some("todo")
    });
    for child in &mut node.children {
        derive_todo_children(child);
    }
}

fn sorted(ids: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut ids: Vec<String> = ids.into_iter().collect();
    ids.sort();
    ids
}

#[test]
fn every_case_agrees_with_the_shared_corpus() {
    let corpus: Corpus = serde_json::from_str(CORPUS).expect("the corpus parses");
    assert!(!corpus.cases.is_empty(), "the corpus has cases");

    for case in &corpus.cases {
        let mut root = corpus
            .boards
            .get(&case.board)
            .unwrap_or_else(|| panic!("{}: no board named {}", case.name, case.board))
            .clone();
        derive_todo_children(&mut root);
        let filter = BoardFilter::from(&case.filter);

        let pruned = tree::prune_tree(&root, &filter);
        let mindmap: BTreeSet<String> = tree::kept_ids(&pruned)
            .into_iter()
            .filter(|id| id != &root.facts.id)
            .collect();
        assert_eq!(
            mindmap.into_iter().collect::<Vec<_>>(),
            sorted(case.mindmap.clone()),
            "{}: the Mindmap kept different nodes",
            case.name
        );

        let rows = list::flatten(&root, NodeKind::Task);
        let kept_rows = rows
            .iter()
            .filter(|row| list::passes_row(row.as_row(), &filter))
            .map(|row| row.node.id.clone());
        assert_eq!(
            sorted(kept_rows),
            sorted(case.list.clone()),
            "{}: the List View kept different task rows",
            case.name
        );

        let commitments = list::flatten(&root, NodeKind::Commitment);
        let kept_commitments = commitments
            .iter()
            .filter(|row| list::passes_commitment_row(row.as_row(), &filter))
            .map(|row| row.node.id.clone());
        assert_eq!(
            sorted(kept_commitments),
            sorted(case.commitments.clone()),
            "{}: the commitments band kept different rows",
            case.name
        );

        let expectations = list::flatten(&root, NodeKind::Expectation);
        let kept_expectations = expectations
            .iter()
            .filter(|row| list::passes_expectation_row(row.as_row(), &filter))
            .map(|row| row.node.id.clone());
        assert_eq!(
            sorted(kept_expectations),
            sorted(case.expectations.clone()),
            "{}: the List View kept different expectation rows",
            case.name
        );
    }
}

#[test]
fn every_preset_is_covered() {
    let corpus: Corpus = serde_json::from_str(CORPUS).expect("the corpus parses");
    // A preset with no case is a preset nothing holds the two implementations to, which is the one
    // failure this whole corpus exists to prevent.
    for preset in [
        Preset::All,
        Preset::Plan,
        Preset::Start,
        Preset::Do,
        Preset::Backlog,
    ] {
        assert!(
            corpus
                .cases
                .iter()
                .any(|case| case.filter.preset == preset && !case.filter.unblock),
            "no case covers {preset:?}"
        );
    }
    assert!(
        corpus.cases.iter().any(|case| case.filter.unblock),
        "no case covers Unblock"
    );
    assert!(
        corpus.cases.iter().any(|case| case.filter.expectations),
        "no case covers the Expectations option"
    );
    assert!(
        corpus.cases.iter().any(|case| case.filter.review),
        "no case covers the Review option"
    );
}
