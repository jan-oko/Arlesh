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

/// How many looks at the window, and how long apart, before giving up: two seconds. A window just
/// shown is mapped a moment later, and a notification center that holds the keyboard closes a moment
/// after its button is pressed, handing focus back to whichever window had it before.
pub const ATTEMPTS: u32 = 20;
/// The wait between two of them.
pub const BETWEEN: Duration = Duration::from_millis(100);
/// How many looks in a row must find the window active before it is left alone, so that a user who
/// then moves on is not pulled back.
pub const SETTLED: u32 = 5;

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

#[derive(Deserialize)]
struct Active {
    /// Missing where no window is active.
    #[serde(default)]
    address: String,
}

fn read<T: for<'de> Deserialize<'de>>(socket: &impl Socket, request: &str) -> Result<T, String> {
    let reply = socket.ask(request).map_err(|error| error.to_string())?;
    serde_json::from_str(&reply).map_err(|error| error.to_string())
}

/// One look at the window of the process `pid` titled `title`: whether it is the active one, asking
/// for it to be where it is not.
fn look(socket: &impl Socket, pid: u32, title: &str) -> Result<bool, String> {
    let clients: Vec<Client> = read(socket, "j/clients")?;
    let found = clients
        .iter()
        .find(|client| client.pid == i64::from(pid) && client.title == title)
        .ok_or_else(|| "the window is not listed".to_owned())?;
    if read::<Active>(socket, "j/activewindow")?.address == found.address {
        return Ok(true);
    }
    // Hyprland's dispatchers are Lua expressions, and a failure is told in the reply's text.
    let reply = socket
        .ask(&format!(
            "/dispatch hl.dsp.focus({{ window = \"address:{}\" }})",
            found.address
        ))
        .map_err(|error| error.to_string())?;
    match reply.trim() {
        "ok" => Ok(false),
        said => Err(said.to_owned()),
    }
}

/// Focuses the window of the process `pid` titled `title` and sees that it stays so, waiting
/// `pause` between the looks. An error is a window that was never seen active.
pub fn focus(socket: &impl Socket, pid: u32, title: &str, pause: impl Fn()) -> Result<(), String> {
    let mut in_a_row = 0;
    let mut was_active = false;
    let mut failure = "the window did not become active".to_owned();
    for attempt in 0..ATTEMPTS {
        if attempt > 0 {
            pause();
        }
        match look(socket, pid, title) {
            Ok(true) => {
                was_active = true;
                in_a_row += 1;
                if in_a_row == SETTLED {
                    break;
                }
            }
            Ok(false) => in_a_row = 0,
            Err(error) => {
                in_a_row = 0;
                failure = error;
            }
        }
    }
    if was_active {
        Ok(())
    } else {
        Err(failure)
    }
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
