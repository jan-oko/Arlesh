use super::*;
use crate::nodes::id::tid;
use crate::nodes::id::DerivedId;

fn entry(table: NodeTable, id: i64, title: &str, parent: Option<(NodeTable, i64)>) -> Entry {
    Entry {
        table,
        id: NodeId::Stored(tid(id)),
        kind: table.as_str().to_string(),
        title: title.into(),
        parent: parent.map(|(table, id)| (table, NodeId::Stored(tid(id)))),
    }
}

/// Growth › Code › Arlesh › Features, and a task under Features.
fn board() -> NodeNames {
    NodeNames::from_entries(vec![
        entry(NodeTable::Domain, 1, "Growth", None),
        entry(NodeTable::Domain, 2, "Code", Some((NodeTable::Domain, 1))),
        entry(NodeTable::Domain, 3, "Arlesh", Some((NodeTable::Domain, 2))),
        entry(NodeTable::Goal, 4, "Features", Some((NodeTable::Domain, 3))),
        entry(NodeTable::Task, 5, "Search", Some((NodeTable::Goal, 4))),
    ])
}

#[test]
fn a_stored_nodes_full_id_is_its_row_uuid() {
    let id = full_id(NodeTable::Task, &NodeId::Stored(tid(5)));

    assert_eq!(id, tid(5).to_string());
    assert_eq!(
        id,
        full_id(NodeTable::Goal, &NodeId::Stored(tid(5))),
        "the kind is not part of it"
    );
    assert_ne!(id, full_id(NodeTable::Task, &NodeId::Stored(tid(6))));
}

#[test]
fn a_derived_row_keeps_its_own_uuid() {
    let derived = DerivedId::of_key("flow_task:1:x:0");

    assert_eq!(
        full_id(NodeTable::Task, &NodeId::Derived(derived.clone())),
        derived.as_str()
    );
}

#[test]
fn every_short_id_is_three_or_more_digits_that_no_other_node_matches() {
    let names = board();

    for node in &names.nodes {
        assert!(node.short_id.len() >= SHORTEST, "{}", node.short_id);
        // The board's ids are time-ordered, so they are named from the end.
        assert!(node.hex.ends_with(&node.short_id));
        let sharing = names
            .nodes
            .iter()
            .filter(|other| {
                other.hex.starts_with(&node.short_id) || other.hex.ends_with(&node.short_id)
            })
            .count();
        assert_eq!(sharing, 1, "{} is unique", node.short_id);
    }
}

#[test]
fn a_short_id_grows_only_as_far_as_a_collision_needs() {
    let names = NodeNames::from_entries(Vec::new());
    assert!(names.nodes.is_empty());

    // Two ids sharing their first five digits need six to tell apart; a third that shares
    // nothing needs only three.
    let names = with_short_ids(vec![
        named("f00000", NodeTable::Task, 3),
        named("abcde2", NodeTable::Task, 2),
        named("abcde1", NodeTable::Task, 1),
    ]);
    let short = |id: i64| {
        names
            .short_id(NodeTable::Task, &NodeId::Stored(tid(id)))
            .unwrap_or("")
    };
    assert_eq!(short(1), "abcde1");
    assert_eq!(short(2), "abcde2");
    assert_eq!(short(3), "f00");
}

fn named(hex: &str, table: NodeTable, id: i64) -> Named {
    Named {
        short_id: String::new(),
        id: hex.into(),
        node_id: NodeId::Stored(tid(id)),
        kind: "task".into(),
        title: format!("task {id}"),
        path: String::new(),
        table,
        hex: hex.into(),
    }
}

fn with_short_ids(nodes: Vec<Named>) -> NodeNames {
    NodeNames::from_named(nodes)
}

#[test]
fn a_short_id_a_longer_prefix_and_the_full_id_all_resolve() {
    let names = board();
    let search = names
        .nodes
        .iter()
        .find(|node| node.title == "Search")
        .cloned()
        .expect("the task is named");

    for text in [
        search.short_id.clone(),
        search.hex[search.hex.len().saturating_sub(search.short_id.len() + 1)..].to_string(),
        search.id.clone(),
        search.id.to_uppercase(),
    ] {
        let resolved = names.resolve(&text).expect("it names the task");
        assert_eq!(resolved.node_id, NodeId::Stored(tid(5)), "{text}");
    }
}

#[test]
fn a_prefix_shared_by_several_nodes_lists_them_with_their_paths() {
    let names = with_short_ids({
        let mut nodes = vec![
            named("abcde1", NodeTable::Task, 1),
            named("abcde2", NodeTable::Task, 2),
        ];
        nodes[0].path = "Growth › Code".into();
        nodes
    });

    match names.resolve("abc") {
        Err(IdRefusal::Ambiguous(candidates)) => {
            let shorts: Vec<&str> = candidates
                .iter()
                .map(|node| node.short_id.as_str())
                .collect();
            assert_eq!(shorts, vec!["abcde1", "abcde2"]);
            assert_eq!(candidates[0].path, "Growth › Code");
        }
        other => panic!("expected ambiguity, got {other:?}"),
    }
}

#[test]
fn nothing_shorter_than_three_digits_or_that_is_not_hex_resolves() {
    let names = board();

    assert!(matches!(names.resolve("ab"), Err(IdRefusal::Unknown)));
    assert!(matches!(names.resolve("xyz1"), Err(IdRefusal::Unknown)));
    assert!(matches!(
        names.resolve("fffffffff"),
        Err(IdRefusal::Unknown)
    ));
}

#[test]
fn a_path_names_the_nearest_three_ancestors_outermost_first() {
    let names = board();
    let path = |title: &str| {
        names
            .nodes
            .iter()
            .find(|node| node.title == title)
            .map(|node| node.path.clone())
            .unwrap_or_default()
    };

    assert_eq!(path("Growth"), "");
    assert_eq!(path("Arlesh"), "Growth › Code");
    assert_eq!(path("Search"), "… › Code › Arlesh › Features");
}

#[test]
fn a_node_not_yet_listed_gets_the_short_id_it_would_have_among_them() {
    let names = with_short_ids(vec![
        named("abcde1", NodeTable::Task, 1),
        named("f00000", NodeTable::Task, 3),
    ]);

    assert_eq!(
        names.short_id_among("abcd99"),
        "abcd9",
        "past its neighbour's shared digits"
    );
    assert_eq!(
        names.short_id_among("123c56"),
        "123",
        "sharing nothing, three digits"
    );
    assert_eq!(
        names.short_id_among("abcde1"),
        "abc",
        "a listed node is not its own neighbour"
    );
}

#[test]
fn a_digit_only_short_id_is_handed_out_and_resolves() {
    let names = with_short_ids(vec![
        named("269590f6", NodeTable::Task, 1),
        named("2a0000", NodeTable::Task, 2),
    ]);

    assert_eq!(
        names.short_id(NodeTable::Task, &NodeId::Stored(tid(1))),
        Some("269")
    );
    assert!(matches!(
        names.resolve("269").map(|node| node.node_id.clone()),
        Ok(id) if id == NodeId::Stored(tid(1))
    ));
}

#[test]
fn a_decimal_string_is_a_prefix_never_a_row_number() {
    let names = with_short_ids(vec![
        named("269590f6", NodeTable::Task, 1),
        named("abc123", NodeTable::Task, 269),
    ]);

    // "269" matches only the node whose id starts with those digits, not the node numbered 269.
    assert!(matches!(
        names.resolve("269").map(|node| node.node_id.clone()),
        Ok(id) if id == NodeId::Stored(tid(1))
    ));
    assert!(matches!(
        names.resolve("abc").map(|node| node.node_id.clone()),
        Ok(id) if id == NodeId::Stored(tid(269))
    ));
}

#[test]
fn a_short_id_is_the_shortest_unshared_prefix_with_no_row_number_to_avoid() {
    let names = with_short_ids(vec![
        named("269590f6", NodeTable::Task, 1),
        named("abc123", NodeTable::Task, 269),
        named("2695f000", NodeTable::Goal, 2695),
        named("777000", NodeTable::Task, 7),
    ]);

    for node in &names.nodes {
        assert!(node.short_id.len() >= SHORTEST);
    }
    assert_eq!(
        names.short_id(NodeTable::Task, &NodeId::Stored(tid(1))),
        Some("26959"),
        "past the 2695 it shares with another"
    );
    assert_eq!(
        names.short_id(NodeTable::Task, &NodeId::Stored(tid(7))),
        Some("777"),
        "three digits when nothing is shared"
    );
    assert_eq!(
        names.short_id_among("269500"),
        "26950",
        "a node not yet listed obeys the same rule"
    );
}

#[test]
fn a_node_of_another_kind_is_named_in_the_refusal() {
    let names = with_short_ids(vec![named("abc123", NodeTable::Goal, 4)]);

    assert!(matches!(
        names.resolve_as("abc", Some(NodeTable::Task)),
        Err(IdRefusal::WrongKind(node)) if node.node_id == NodeId::Stored(tid(4))
    ));
    assert!(names.resolve_as("abc", Some(NodeTable::Goal)).is_ok());
    assert!(matches!(
        names.resolve_as("4", Some(NodeTable::Goal)),
        Err(IdRefusal::Unknown)
    ));
}

/// A version-7 id: the first 12 digits are the time, `tail` fills the last 12 digits.
fn v7(time: &str, tail: &str) -> String {
    format!("{time}7a23{}{tail}", "8227")
}

fn short_of(names: &NodeNames, id: i64) -> String {
    names
        .short_id(NodeTable::Task, &NodeId::Stored(tid(id)))
        .unwrap_or("")
        .to_string()
}

#[test]
fn two_time_ordered_ids_made_in_the_same_millisecond_are_named_from_their_end() {
    let names = with_short_ids(vec![
        named(&v7("01a23d9b3c06", "16fded057388"), NodeTable::Task, 1),
        named(&v7("01a23d9b3c06", "2a1e00bc9f45"), NodeTable::Task, 2),
    ]);

    assert_eq!(short_of(&names, 1), "388");
    assert_eq!(short_of(&names, 2), "f45");
}

#[test]
fn a_time_ordered_short_id_lengthens_until_no_other_suffix_shares_it() {
    let names = with_short_ids(vec![
        named(&v7("01a23d9b3c06", "16fded057388"), NodeTable::Task, 1),
        named(&v7("01a23d9b3c07", "000000007388"), NodeTable::Task, 2),
    ]);

    assert_eq!(short_of(&names, 1), "57388");
    assert_eq!(short_of(&names, 2), "07388");
}

#[test]
fn an_id_that_is_not_time_ordered_keeps_its_prefix_short_id() {
    let v5 = "142f0e3c8b5d5a2f9c1e6b7a4d3c2b1a";
    let names = with_short_ids(vec![
        named(v5, NodeTable::Task, 1),
        named(&v7("01a23d9b3c06", "16fded057388"), NodeTable::Task, 2),
    ]);

    assert_eq!(short_of(&names, 1), "142");
    assert_eq!(short_of(&names, 2), "388");
}

#[test]
fn a_suffix_short_id_that_another_node_starts_with_lengthens() {
    // The v5 node starts with the digits the v7 node ends with.
    let v5 = "388f0e3c8b5d5a2f9c1e6b7a4d3c2b1a";
    let names = with_short_ids(vec![
        named(v5, NodeTable::Task, 1),
        named(&v7("01a23d9b3c06", "16fded057388"), NodeTable::Task, 2),
    ]);

    assert_eq!(
        short_of(&names, 2),
        "7388",
        "388 would also be a prefix of the other"
    );
    assert_eq!(
        short_of(&names, 1),
        "388f",
        "and the other lengthens past the suffix it shadows"
    );
    assert_eq!(
        names.resolve("7388").map(|n| n.node_id.clone()).ok(),
        Some(NodeId::Stored(tid(2)))
    );
    assert_eq!(
        names.resolve("388f").map(|n| n.node_id.clone()).ok(),
        Some(NodeId::Stored(tid(1)))
    );
}

#[test]
fn a_prefix_short_id_that_another_node_ends_with_lengthens() {
    let v5 = "abc0e3c8b5d5a2f9c1e6b7a4d3c2b1a9";
    let names = with_short_ids(vec![
        named(v5, NodeTable::Task, 1),
        named(&v7("01a23d9b3c06", "16fded057abc"), NodeTable::Task, 2),
    ]);

    assert_eq!(short_of(&names, 1), "abc0");
    assert_eq!(short_of(&names, 2), "7abc");
}

#[test]
fn every_short_id_names_exactly_its_own_node_among_mixed_kinds() {
    let mut nodes = Vec::new();
    for index in 0..40_i64 {
        let tail = format!("{:012x}", index * 7919 % 4096);
        nodes.push(named(
            &v7("01a23d9b3c06", &tail),
            NodeTable::Task,
            index + 1,
        ));
        let prefix = format!(
            "{:03x}0e3c8b5d5a2f9c1e6b7a4d3c2b1{:x}",
            index * 13 % 4096,
            index % 16
        );
        nodes.push(named(&prefix, NodeTable::Task, index + 100));
    }
    let names = with_short_ids(nodes);

    for node in &names.nodes {
        let resolved = names
            .resolve(&node.short_id)
            .map(|found| found.node_id.clone());
        assert_eq!(
            resolved.ok(),
            Some(node.node_id.clone()),
            "{}",
            node.short_id
        );
    }
}

#[test]
fn a_text_that_is_one_nodes_prefix_and_anothers_suffix_is_ambiguous() {
    let names = with_short_ids(vec![
        named("abc0e3c8b5d5a2f9c1e6b7a4d3c2b1a9", NodeTable::Task, 1),
        named("1230e3c8b5d5a2f9c1e6b7a4d3c2babc", NodeTable::Task, 2),
    ]);

    assert!(matches!(names.resolve("abc"), Err(IdRefusal::Ambiguous(found)) if found.len() == 2));
}

#[test]
fn a_suffix_resolves_and_the_full_id_wins_outright() {
    let full = v7("01a23d9b3c06", "16fded057388");
    let names = with_short_ids(vec![named(&full, NodeTable::Task, 1)]);

    assert_eq!(
        names.resolve("7388").map(|n| n.node_id.clone()).ok(),
        Some(NodeId::Stored(tid(1)))
    );
    assert_eq!(
        names
            .resolve("16fd-ed05-7388")
            .map(|n| n.node_id.clone())
            .ok(),
        Some(NodeId::Stored(tid(1)))
    );
    assert_eq!(
        names.resolve(&full).map(|n| n.node_id.clone()).ok(),
        Some(NodeId::Stored(tid(1)))
    );
}

#[test]
fn a_time_ordered_node_not_yet_listed_gets_the_suffix_short_id_it_would_have() {
    let names = with_short_ids(vec![named(
        &v7("01a23d9b3c06", "16fded057388"),
        NodeTable::Task,
        1,
    )]);

    assert_eq!(
        names.short_id_among(&v7("01a23d9b3c08", "00000000a111")),
        "111"
    );
    assert_eq!(
        names.short_id_among(&v7("01a23d9b3c08", "0000000b7388")),
        "b7388"
    );
    assert_eq!(
        names.short_id_among(&v7("01a23d9b3c06", "16fded057388")),
        "388",
        "a listed node is not its own collision"
    );
}
