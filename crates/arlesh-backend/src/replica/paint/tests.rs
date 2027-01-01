use super::*;
use serde_json::json;

fn named(ids: &[&str]) -> HashSet<String> {
    ids.iter().map(|id| (*id).to_owned()).collect()
}

fn written(columns: &[&str]) -> BTreeSet<String> {
    columns.iter().map(|column| (*column).to_owned()).collect()
}

#[test]
fn only_the_named_nodes_written_fields_are_painted() {
    let answer =
        json!({"outcome": "written", "goal": {"id": "g1", "title": "T", "status": "achieved"}});

    let items = painted(
        &answer,
        &named(&["g1"]),
        &written(&["status"]),
        &HashMap::new(),
    );

    assert_eq!(items.len(), 1);
    assert_eq!(
        Value::Object(items[0].fields.clone()),
        json!({"status": "achieved"})
    );
}

#[test]
fn a_field_held_in_several_columns_is_painted_when_one_changes() {
    let answer = json!({"id": "g1", "plan": {"a": 1}, "position": 2});

    let items = painted(
        &answer,
        &named(&["g1"]),
        &written(&["plan_end_id"]),
        &HashMap::new(),
    );

    assert_eq!(
        Value::Object(items[0].fields.clone()),
        json!({"plan": {"a": 1}})
    );
}

#[test]
fn a_node_the_press_did_not_name_is_left_to_the_board() {
    let answer = json!({"id": "other", "status": "achieved"});

    assert!(painted(
        &answer,
        &named(&["g1"]),
        &written(&["status"]),
        &HashMap::new()
    )
    .is_empty());
}

#[test]
fn a_tasks_status_is_painted_as_the_board_will_serve_it_or_not_at_all() {
    let row = json!({"kind": "ordinary", "status": "started"});
    let served = json!({"kind": "ordinary", "status": "in_progress"});
    let answer = json!({"id": "t1", "compound": false, "title": "T", "status": row});
    let changed = written(&["status", "title"]);

    let known = HashMap::from([("t1".to_owned(), served.clone())]);
    let items = painted(&answer, &named(&["t1"]), &changed, &known);
    assert_eq!(items[0].fields["status"], served);

    let items = painted(&answer, &named(&["t1"]), &changed, &HashMap::new());
    assert!(!items[0].fields.contains_key("status"));
    assert_eq!(items[0].fields["title"], json!("T"));
}

/// A drag goes through the same kind of gesture, and shows as it did: the board says where.
#[test]
fn only_the_moves_of_a_paste_are_told_from_the_arguments() {
    let steps = serde_json::json!([
        { "op": "move", "kind": "domain", "id": "a", "parent_kind": "aspect", "parent": "b", "position": 1 },
        { "op": "duplicate", "kind": "task", "id": "c", "parent_kind": "task", "parent_id": "d", "position": 2 },
    ]);

    let shown = moved(&serde_json::json!(["paste", steps.clone()]));

    assert_eq!(shown.len(), 1);
    assert_eq!(shown[0].id, "a");
    assert_eq!(shown[0].fields.get("parent_type"), None);
    assert!(moved(&serde_json::json!(["move-node", steps])).is_empty());
}
