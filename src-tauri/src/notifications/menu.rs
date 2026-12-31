//! Closing the desktop's notification menu before a press opens a window of the app.
//!
//! DankMaterialShell draws its menu above ordinary windows and leaves it open when an action is
//! clicked with the mouse, so a window opened from it would appear underneath. It is asked to close
//! through its own command. Only quickshell's notification service is asked, and other shells use
//! that too, where the command is missing and nothing happens.

use std::{
    io,
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

#[cfg(test)]
mod tests;

/// Why a menu could not be closed.
#[derive(Debug, thiserror::Error)]
pub enum MenuError {
    /// The command could not be run: most often it is not installed.
    #[error("could not run it: {0}")]
    NotRun(#[from] io::Error),
    /// It ran and said no.
    #[error("it failed: {0}")]
    Failed(std::process::ExitStatus),
    /// It did not end in time and was stopped.
    #[error("it did not answer in time")]
    Slow,
}

/// The notification menu of the desktop.
pub trait Menu: Send + Sync {
    /// Closes it, if it is open. Blocks, for a bounded time.
    fn close(&self) -> Result<(), MenuError>;
}

/// DankMaterialShell's, closed by its `dms` command.
pub struct Dms {
    program: &'static str,
    arguments: &'static [&'static str],
    within: Duration,
}

impl Default for Dms {
    fn default() -> Self {
        Self {
            program: "dms",
            arguments: &["ipc", "call", "notifications", "close"],
            within: Duration::from_secs(1),
        }
    }
}

impl Menu for Dms {
    fn close(&self) -> Result<(), MenuError> {
        let mut child = Command::new(self.program)
            .args(self.arguments)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()?;
        let until = Instant::now() + self.within;
        loop {
            match child.try_wait()? {
                Some(status) if status.success() => return Ok(()),
                Some(status) => return Err(MenuError::Failed(status)),
                None if Instant::now() < until => thread::sleep(Duration::from_millis(10)),
                None => {
                    child.kill()?;
                    child.wait()?;
                    return Err(MenuError::Slow);
                }
            }
        }
    }
}
