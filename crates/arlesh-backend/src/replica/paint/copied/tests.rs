use super::*;
use serde_json::json;

#[test]
fn only_a_paste_of_copies_is_read_for_roots() {
    let steps = json!([
        {"op": "move", "kind": "task", "id": "a", "parent_kind": "task", "parent": "p", "position": 0},
        {"op": "duplicate", "kind": "task", "id": "b", "parent_kind": "task", "parent_id": "p", "position": 1},
    ]);

    let roots = roots_of(&json!(["paste", steps]));

    assert_eq!(roots.len(), 1);
    assert_eq!(roots[0].id, "b");
    assert!(roots_of(&json!(["move_node", steps])).is_empty());
}

#[test]
fn the_walk_stops_at_a_derived_node_and_takes_only_what_hangs_from_the_roots() {
    let (root, child, other) = (
        "01890000-0000-7000-8000-000000000001",
        "01890000-0000-7000-8000-000000000002",
        "01890000-0000-7000-8000-000000000003",
    );
    let board = json!({
        "domains": [],
        "tasks": [
            {"id": root, "parent_id": "elsewhere"},
            {"id": child, "parent_id": root},
            {"id": other, "parent_id": "elsewhere"},
            {"id": "not-a-row-id", "parent_id": root},
        ],
    });
    let roots = [Root {
        id: root.to_owned(),
        kind: "task".to_owned(),
        parent_kind: "project".to_owned(),
        parent_id: "p".to_owned(),
        position: 0,
    }];

    let found = subtree(&board, &roots);

    assert_eq!(found, HashSet::from([root, child]));
}
