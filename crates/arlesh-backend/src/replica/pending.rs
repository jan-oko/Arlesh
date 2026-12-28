//! Which nodes have writes that are not finished, as the windows are told (ADR 0017).
//!
//! A node is unfinished while a write of it is in the queue. Once the queue lets it go, the board
//! holding the outcome may still be on its way: the node is then told with the revision that board
//! will have, and the window drops it when it holds that revision. Every telling is the whole set.

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

use serde::Serialize;

/// One node with a write that is not finished.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PendingNode {
    /// The node's id, as the board names it.
    pub id: String,
    /// `None` while a write of the node is queued; afterwards the revision whose board shows the
    /// outcome.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub until: Option<u64>,
}

/// The unfinished nodes.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct PendingNodes {
    /// The run of the Replica's publisher, whose revisions `until` counts.
    pub epoch: String,
    /// Which telling of this run this is: an older one that arrives late is ignored.
    pub version: u64,
    /// The nodes.
    pub nodes: Vec<PendingNode>,
}

/// Told the unfinished nodes when they change: the shell turns it into `board-pending`.
pub type OnPending = Arc<dyn Fn(&PendingNodes) + Send + Sync>;

/// Turns what the queue holds into what the windows are told.
#[derive(Debug, Default)]
pub struct Tracker {
    queued: BTreeSet<String>,
    finishing: BTreeMap<String, u64>,
    version: u64,
}

impl Tracker {
    /// Takes in the nodes the queue holds now. `fence` is the newest revision counted and
    /// `published` the newest a board has been published for. Answers what to tell the windows
    /// when the queued set changed.
    pub fn update(
        &mut self,
        queued: BTreeSet<String>,
        epoch: &str,
        fence: u64,
        published: Option<u64>,
    ) -> Option<PendingNodes> {
        if queued == self.queued {
            return None;
        }
        self.finishing
            .retain(|_, until| published.is_none_or(|revision| *until > revision));
        for id in self.queued.difference(&queued) {
            self.finishing.insert(id.clone(), fence);
        }
        for id in &queued {
            self.finishing.remove(id);
        }
        self.queued = queued;
        self.version += 1;
        let waiting = self.queued.iter().map(|id| PendingNode {
            id: id.clone(),
            until: None,
        });
        let finishing = self.finishing.iter().map(|(id, until)| PendingNode {
            id: id.clone(),
            until: Some(*until),
        });
        Some(PendingNodes {
            epoch: epoch.to_owned(),
            version: self.version,
            nodes: waiting.chain(finishing).collect(),
        })
    }
}

#[cfg(test)]
mod tests;
