//! A way to get a change stuck on purpose, to try the warning by hand. Only in a debug build or
//! one built with the `stuck-hook` feature, as a box is: a release has none of this.
//!
//! A write whose arguments hold `!stuck` never finishes on the device; `!stuck-server` is never
//! answered by the server (it is not sent). A number after it, `!stuck 40`, lets it through after
//! that many seconds.

use std::{sync::Arc, time::Duration};

use super::queue::{strings_in, Op};

const DEVICE: &str = "!stuck";
const SERVER: &str = "!stuck-server";

/// How long the write that names `marker` is to be held; `None` when it does not.
fn hold(args: &serde_json::Value, marker: &str) -> Option<Duration> {
    strings_in(args).iter().find_map(|text| {
        let (_, after) = text.split_once(marker)?;
        if after.starts_with('-') {
            return None;
        }
        let seconds = after.split_whitespace().next().and_then(|n| n.parse().ok());
        Some(seconds.map_or(Duration::MAX, Duration::from_secs))
    })
}

/// Makes `op` wait, where its arguments ask for that.
pub(super) fn apply(op: &mut Op) {
    if let (Some(wait), Some(local)) = (hold(&op.args, DEVICE), op.local.clone()) {
        op.local = Some(Arc::new(move |backend| {
            let local = Arc::clone(&local);
            Box::pin(async move {
                tokio::time::sleep(wait).await;
                local(backend).await
            })
        }));
    }
    if let Some(wait) = hold(&op.args, SERVER) {
        let remote = Arc::clone(&op.remote);
        op.remote = Arc::new(move |backend| {
            let remote = Arc::clone(&remote);
            Box::pin(async move {
                tokio::time::sleep(wait).await;
                remote(backend).await
            })
        });
    }
}
