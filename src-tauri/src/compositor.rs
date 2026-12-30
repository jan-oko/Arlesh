//! Bringing one of the app's windows to the user.
//!
//! Asking for focus is not enough on Hyprland: with `misc:focus_on_activate` off, its default, a
//! window that asks for attention stays where it is. So there the compositor is asked, over its own
//! socket, to focus the window, which also goes to the workspace it is on. Elsewhere, and when that
//! fails, the window asks for focus as ever.

use std::{io, time::Duration};

use serde::Deserialize;

#[cfg(test)]
mod tests;

/// How often, and how long apart, a window just shown is looked for before giving up: showing a
/// hidden window maps it a moment later.
pub const ATTEMPTS: u32 = 20;
/// The wait between two of them.
pub const BETWEEN: Duration = Duration::from_millis(50);

/// The compositor's socket: one request, one reply.
pub trait Socket {
    /// Sends `request` and reads the whole reply.
    fn ask(&self, request: &str) -> io::Result<String>;
}

#[derive(Deserialize)]
struct Client {
    address: String,
    pid: i64,
    title: String,
}

/// One go at focusing the window of the process `pid` titled `title`.
fn focus_once(socket: &impl Socket, pid: u32, title: &str) -> Result<(), String> {
    let listed = socket.ask("j/clients").map_err(|error| error.to_string())?;
    let clients: Vec<Client> = serde_json::from_str(&listed).map_err(|error| error.to_string())?;
    let found = clients
        .iter()
        .find(|client| client.pid == i64::from(pid) && client.title == title)
        .ok_or_else(|| "the window is not listed".to_owned())?;
    // Hyprland's dispatchers are Lua expressions, and a failure is told in the reply's text.
    let reply = socket
        .ask(&format!(
            "/dispatch hl.dsp.focus({{ window = \"address:{}\" }})",
            found.address
        ))
        .map_err(|error| error.to_string())?;
    match reply.trim() {
        "ok" => Ok(()),
        said => Err(said.to_owned()),
    }
}

/// Focuses the window of the process `pid` titled `title`, waiting `pause` between the goes.
pub fn focus(socket: &impl Socket, pid: u32, title: &str, pause: impl Fn()) -> Result<(), String> {
    let mut last = focus_once(socket, pid, title);
    for _ in 1..ATTEMPTS {
        if last.is_ok() {
            break;
        }
        pause();
        last = focus_once(socket, pid, title);
    }
    last
}

/// Hyprland's request socket, where this session runs one.
#[cfg(target_os = "linux")]
pub struct Hyprland(std::path::PathBuf);

#[cfg(target_os = "linux")]
impl Hyprland {
    /// How long the compositor has to answer.
    const ANSWER: Duration = Duration::from_secs(1);

    /// The socket of the session named by the environment, or `None` outside Hyprland.
    pub fn of_this_session() -> Option<Self> {
        let session = std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE")?;
        let runtime = std::env::var_os("XDG_RUNTIME_DIR")?;
        let mut path = std::path::PathBuf::from(runtime);
        path.push("hypr");
        path.push(session);
        path.push(".socket.sock");
        Some(Self(path))
    }
}

#[cfg(target_os = "linux")]
impl Socket for Hyprland {
    fn ask(&self, request: &str) -> io::Result<String> {
        use std::io::{Read, Write};
        let mut stream = std::os::unix::net::UnixStream::connect(&self.0)?;
        stream.set_read_timeout(Some(Self::ANSWER))?;
        stream.set_write_timeout(Some(Self::ANSWER))?;
        stream.write_all(request.as_bytes())?;
        let mut reply = String::new();
        stream.read_to_string(&mut reply)?;
        Ok(reply)
    }
}
