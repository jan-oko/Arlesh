use std::collections::BTreeSet;

use arlesh_core::nodes::{
    id::{parse_row_id, NodeId},
    key::DerivedKey,
};
use serde_json::json;

use super::subjects;

fn set(ids: &[&str]) -> BTreeSet<String> {
    ids.iter().map(|id| (*id).to_owned()).collect()
}

#[test]
fn an_update_is_of_the_node_it_names_and_not_of_the_parent_it_moves_to() {
    let args = json!(["task", {"parent_id": "parent"}, null]);
    assert_eq!(subjects("update_task", &args, &json!({})), set(&["task"]));
}

#[test]
fn a_create_is_of_the_row_it_makes_and_not_of_its_parent() {
    let args = json!([{"id": "made", "parent_id": "parent"}]);
    assert_eq!(subjects("create_task", &args, &json!({})), set(&["made"]));
}

#[test]
fn a_duplicate_is_of_the_copy() {
    let args = json!(["source", "project", "parent", 0]);
    let answer = json!({"copy": {"id": "copy"}, "left_behind": []});
    assert_eq!(subjects("duplicate_task", &args, &answer), set(&["copy"]));
    assert_eq!(
        subjects("duplicate_flow_item", &args, &json!("copy")),
        set(&["copy"])
    );
    assert_eq!(
        subjects("start_flow", &args, &json!({"root_id": "root"})),
        set(&["root"])
    );
}

#[test]
fn a_write_that_names_its_node_elsewhere_is_of_that_node() {
    let answer = json!(null);
    let tagged = json!(["task", "task-id", ["why"]]);
    assert_eq!(
        subjects("set_block_reasons", &tagged, &answer),
        set(&["task-id"])
    );
    let dependency = json!(["flow", "flow_task", "dependent", "flow_goal", "on"]);
    assert_eq!(
        subjects("add_flow_dependency", &dependency, &answer),
        set(&["dependent"])
    );
    let nodes = json!([[{"kind": "task", "id": "a"}, {"kind": "info", "id": "b"}]]);
    assert_eq!(subjects("delete_nodes", &nodes, &answer), set(&["a", "b"]));
}

#[test]
fn a_spawned_wait_is_marked_as_itself_and_not_as_its_task() {
    let task = "0190b3c0-0000-7000-8000-000000000001";
    let wait = DerivedKey::SpawnedWait(NodeId::Stored(parse_row_id(task).expect("an id")))
        .id()
        .to_string();
    assert_eq!(
        subjects("complete_spawned_wait_check", &json!([task]), &json!(null)),
        set(&[&wait])
    );
}

#[test]
fn a_gesture_is_of_what_each_step_changes() {
    let args = json!(["paste", [
        {"op": "create_task", "request": {"parent_id": "parent"}},
        {"op": "move", "id": "moved", "parent": {"step": 0}},
        {"op": "duplicate", "id": "source", "parent_id": "parent"},
        {"op": "set_tag", "id": {"step": 0}, "tag_id": "tag"},
        {"op": "delete", "node": {"kind": "task", "id": "gone"}},
    ]]);
    let answer = json!([{"id": "made"}, {"id": "moved"}, {"id": "copy"}, null, null]);
    assert_eq!(
        subjects("run_gesture", &args, &answer),
        set(&["made", "moved", "copy", "gone"])
    );
}

#[test]
fn a_write_of_no_node_marks_nothing() {
    let args = json!(["default", true]);
    assert_eq!(
        subjects("set_agent_account_locked", &args, &json!(null)),
        BTreeSet::new()
    );
}
