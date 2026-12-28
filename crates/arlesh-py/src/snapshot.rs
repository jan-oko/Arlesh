//! `GET /backup`'s copy of the database, taken by the core (`arlesh_core::database::snapshot`) so
//! the server process never opens the live file through a second SQLite library.

use std::path::PathBuf;

use arlesh_core::database::snapshot::snapshot;
use arlesh_core::error::WireErrorKind;
use pyo3::prelude::*;

use crate::errors::{raise, Failure};

/// Copies the database at `source` into `target`, which must be missing or empty, as of one moment.
#[pyfunction]
pub(crate) fn snapshot_database(
    py: Python<'_>,
    source: PathBuf,
    target: PathBuf,
) -> PyResult<Bound<'_, PyAny>> {
    pyo3_async_runtimes::tokio::future_into_py(py, async move {
        snapshot(&source, &target)
            .await
            .map_err(|error| raise(Failure::new(WireErrorKind::Database, error.to_string())))
    })
}
