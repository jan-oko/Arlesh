//! What a change is called in the list: its kind, how many nodes it is of, and the node and title
//! a window can name it by. The words are the window's (`src/utils/change-names.ts`).

use serde_json::Value;

use crate::replica::subjects::subjects;

/// A change as the ledger lists it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Description {
    /// A port method's name, or a gesture's.
    pub name: String,
    /// How many nodes it changes.
    pub count: usize,
    /// The node it changes, when it is of one.
    pub node: Option<String>,
    /// The title it gives that node, when it names one.
    pub title: Option<String>,
}

impl Description {
    /// A change of one node known only by its kind.
    pub fn named(name: &str) -> Self {
        Self {
            name: name.to_owned(),
            count: 1,
            ..Self::default()
        }
    }

    /// Reads the change out of the port method `method` and its arguments.
    pub fn of(method: &str, args: &Value) -> Self {
        let node = subjects(method, args, &Value::Null)
            .into_iter()
            .next()
            // A duplicate's copy has no id yet: name it by what is copied.
            .or_else(|| {
                (method != "run_gesture")
                    .then(|| args[0].as_str().map(str::to_owned))
                    .flatten()
            });
        match method {
            // A Saved Tab is no node: it is named by its own name, when the request gives one.
            "create_saved_tab" | "update_saved_tab" | "delete_saved_tab" | "move_saved_tab" => {
                Self {
                    title: args
                        .as_array()
                        .into_iter()
                        .flatten()
                        .find_map(|request| request["name"].as_str().map(str::to_owned)),
                    ..Self::named(method)
                }
            }
            "run_gesture" => gesture(&args[0], &args[1], node),
            "delete_nodes" => Self {
                count: args[0].as_array().map_or(0, Vec::len),
                node,
                ..Self::named(method)
            },
            "send_answer_drafts" => Self {
                count: args[0]["shown"].as_array().map_or(0, Vec::len),
                ..Self::named(method)
            },
            _ => Self {
                node,
                title: args.as_array().into_iter().flatten().find_map(title_of),
                ..Self::named(method)
            },
        }
    }
}

/// The title a request gives: a node's `title`, or a note's `body`.
fn title_of(request: &Value) -> Option<String> {
    ["title", "body"]
        .iter()
        .find_map(|field| request[*field].as_str())
        .filter(|title| !title.trim().is_empty())
        .map(str::to_owned)
}

fn gesture(name: &Value, steps: &Value, node: Option<String>) -> Description {
    let steps = steps.as_array().map(Vec::as_slice).unwrap_or_default();
    let mut name = name.as_str().unwrap_or_default().to_owned();
    // A paste or a move is counted by the nodes it moves, not by the clamps that go with them.
    let moved = steps
        .iter()
        .filter(|step| matches!(step["op"].as_str(), Some("move" | "duplicate")))
        .count();
    let count = if moved > 0 { moved } else { steps.len() };
    let unplans = |step: &Value| step["request"].get("plan").is_some_and(Value::is_null);
    if name.starts_with("plan-") && !steps.is_empty() && steps.iter().all(unplans) {
        name = "unplan-tasks".to_owned();
    }
    Description {
        name,
        count,
        node,
        title: steps.iter().find_map(|step| title_of(&step["request"])),
    }
}

#[cfg(test)]
mod tests;
