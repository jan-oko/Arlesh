use std::collections::BTreeSet;

use super::{PendingNode, PendingNodes, Tracker};

fn set(ids: &[&str]) -> BTreeSet<String> {
    ids.iter().map(|id| (*id).to_owned()).collect()
}

fn node(id: &str, until: Option<u64>) -> PendingNode {
    PendingNode {
        id: id.to_owned(),
        until,
    }
}

fn nodes(told: Option<PendingNodes>) -> Vec<PendingNode> {
    told.expect("a telling").nodes
}

#[test]
fn a_node_the_queue_let_go_is_told_with_the_revision_that_shows_it() {
    let mut tracker = Tracker::default();
    let first = tracker.update(set(&["a"]), "e", 2, Some(1)).expect("told");
    assert_eq!(first.nodes, vec![node("a", None)]);
    assert_eq!(first.epoch, "e");
    let second = tracker.update(set(&[]), "e", 3, Some(2)).expect("told");
    assert_eq!(second.nodes, vec![node("a", Some(3))]);
    assert!(second.version > first.version);
}

#[test]
fn an_unchanged_queue_tells_nothing() {
    let mut tracker = Tracker::default();
    tracker.update(set(&["a"]), "e", 1, None);
    assert_eq!(tracker.update(set(&["a"]), "e", 2, None), None);
    assert_eq!(Tracker::default().update(set(&[]), "e", 1, None), None);
}

#[test]
fn a_finished_node_is_forgotten_once_its_board_is_out() {
    let mut tracker = Tracker::default();
    tracker.update(set(&["a"]), "e", 1, None);
    tracker.update(set(&[]), "e", 2, Some(1));
    assert_eq!(
        nodes(tracker.update(set(&["b"]), "e", 3, Some(2))),
        vec![node("b", None)]
    );
}

#[test]
fn a_node_changed_again_is_queued_again() {
    let mut tracker = Tracker::default();
    tracker.update(set(&["a"]), "e", 1, None);
    tracker.update(set(&[]), "e", 5, None);
    assert_eq!(
        nodes(tracker.update(set(&["a"]), "e", 6, None)),
        vec![node("a", None)]
    );
}
