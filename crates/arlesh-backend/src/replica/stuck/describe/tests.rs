//! What a change is called, and that every kind of change the queue takes has a name
//! (`conformance/change-names.json`, which the window's names are pinned to).

use std::collections::BTreeSet;

use arlesh_core::nodes::gestures::GestureName;
use serde_json::json;

use super::Description;

const CORPUS: &str = include_str!("../../../../../../conformance/change-names.json");

/// Every port method with its kind.
fn methods() -> Vec<(&'static str, &'static str)> {
    macro_rules! list {
        ( $( $port:ident in $module:ident {
                uses { $( $import:item )* }
                methods { $( $kind:ident $name:ident ( $( $arg:ident : $ty:ty ),* ) -> $ret:ty ; )* }
            } )* ) => {
            vec![ $( $( (stringify!($kind), stringify!($name)), )* )* ]
        };
    }
    crate::replica::ports::with_ports!(list)
}

/// Every name a change can be listed under: the methods that go through the queue, and in place of
/// `run_gesture` the gestures it runs. A quick plan that only unplans is named apart.
fn names() -> BTreeSet<String> {
    let queued = ["write", "create", "remote", "undo"];
    let methods = methods()
        .into_iter()
        .filter(|(kind, name)| queued.contains(kind) && *name != "run_gesture")
        .map(|(_, name)| name.to_owned());
    let gestures = GestureName::ALL.iter().map(|name| {
        serde_json::to_value(name)
            .expect("a gesture's name")
            .as_str()
            .expect("a string")
            .to_owned()
    });
    methods
        .chain(gestures)
        .chain(["unplan-tasks".to_owned()])
        .collect()
}

#[test]
fn every_change_the_queue_takes_is_in_the_corpus_the_windows_name() {
    let corpus: BTreeSet<String> = serde_json::from_str(CORPUS).expect("a list of names");

    assert_eq!(
        names(),
        corpus,
        "add the new change to conformance/change-names.json and name it in \
         src/utils/change-names.ts"
    );
}

#[test]
fn a_write_is_named_by_its_node_and_the_title_it_gives() {
    let made = Description::of(
        "update_task",
        &json!(["node-1", {"title": "Order food"}, null]),
    );

    assert_eq!(made.name, "update_task");
    assert_eq!(made.node.as_deref(), Some("node-1"));
    assert_eq!(made.title.as_deref(), Some("Order food"));
    assert_eq!(made.count, 1);
}

#[test]
fn a_saved_tab_change_is_named_by_the_tabs_name_and_marks_no_node() {
    let saved = Description::of("create_saved_tab", &json!([{"id": "t", "name": "Work"}]));
    let renamed = Description::of("update_saved_tab", &json!(["t", {"name": "Home"}]));
    let deleted = Description::of("delete_saved_tab", &json!(["t"]));

    assert_eq!((saved.node, saved.title.as_deref()), (None, Some("Work")));
    assert_eq!(
        (renamed.node, renamed.title.as_deref()),
        (None, Some("Home"))
    );
    assert_eq!((deleted.node, deleted.title), (None, None));
}

#[test]
fn a_paste_is_counted_by_the_nodes_it_pastes() {
    let paste = Description::of(
        "run_gesture",
        &json!(["paste", [
            {"op": "move", "id": "a"},
            {"op": "duplicate", "id": "b"},
        ]]),
    );

    assert_eq!(paste.name, "paste");
    assert_eq!(paste.count, 2);

    // A copy has no id until it is made: the gesture's own name is not taken for a node.
    let copy = Description::of(
        "run_gesture",
        &json!(["paste", [{"op": "duplicate", "id": "b"}]]),
    );
    assert_eq!(copy.node, None);
}

#[test]
fn a_plan_that_only_takes_plans_away_is_an_unplan() {
    let unplan = Description::of(
        "run_gesture",
        &json!(["plan-tasks", [{"op": "update_task", "id": "a", "request": {"plan": null}}]]),
    );
    let plan = Description::of(
        "run_gesture",
        &json!(["plan-tasks", [{"op": "update_task", "id": "a", "request": {"plan": {}}}]]),
    );

    assert_eq!(unplan.name, "unplan-tasks");
    assert_eq!(plan.name, "plan-tasks");
}

#[test]
fn a_delete_is_counted_by_its_nodes() {
    let delete = Description::of("delete_nodes", &json!([[{"id": "a"}, {"id": "b"}]]));

    assert_eq!(delete.count, 2);
}

#[test]
fn an_undo_names_no_node() {
    let undo = Description::of("undo", &serde_json::Value::Null);

    assert_eq!(undo.node, None);
    assert_eq!(undo.count, 1);
}
