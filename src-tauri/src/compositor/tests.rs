use std::cell::RefCell;

use super::*;

/// A compositor that lists the window from its `listed_from`th listing and answers a dispatch with
/// `reply`.
struct Fake {
    listed_from: usize,
    reply: &'static str,
    asked: RefCell<Vec<String>>,
}

impl Socket for Fake {
    fn ask(&self, request: &str) -> io::Result<String> {
        self.asked.borrow_mut().push(request.to_owned());
        if request != "j/clients" {
            return Ok(self.reply.to_owned());
        }
        let listings = self
            .asked
            .borrow()
            .iter()
            .filter(|each| *each == "j/clients")
            .count();
        let ours = if listings >= self.listed_from {
            r#",{"address":"0xb","pid":7,"title":"Arlesh"}"#
        } else {
            ""
        };
        Ok(format!(
            r#"[{{"address":"0xa","pid":8,"title":"Arlesh"}}{ours}]"#
        ))
    }
}

fn fake(listed_from: usize, reply: &'static str) -> Fake {
    Fake {
        listed_from,
        reply,
        asked: RefCell::default(),
    }
}

#[test]
fn the_window_of_this_process_and_title_is_focused_by_its_address() {
    let compositor = fake(1, "ok\n");

    focus(&compositor, 7, "Arlesh", || {}).unwrap();

    assert_eq!(
        compositor.asked.borrow()[1],
        r#"/dispatch hl.dsp.focus({ window = "address:0xb" })"#
    );
}

#[test]
fn a_window_not_yet_mapped_is_looked_for_again() {
    let compositor = fake(3, "ok");

    focus(&compositor, 7, "Arlesh", || {}).unwrap();

    assert_eq!(compositor.asked.borrow().len(), 4);
}

#[test]
fn a_refusal_in_the_reply_and_a_window_never_listed_are_failures() {
    let refused = focus(&fake(1, "warning: window not found"), 7, "Arlesh", || {});
    let missing = focus(&fake(usize::MAX, "ok"), 7, "Arlesh", || {});

    assert_eq!(refused, Err("warning: window not found".to_owned()));
    assert_eq!(missing, Err("the window is not listed".to_owned()));
}

#[cfg(target_os = "linux")]
#[test]
fn the_socket_carries_one_request_and_reads_the_whole_reply() {
    use std::io::{Read, Write};

    let path = std::env::temp_dir().join(format!("arlesh-compositor-{}", std::process::id()));
    let _ = std::fs::remove_file(&path);
    let listener = std::os::unix::net::UnixListener::bind(&path).unwrap();
    let server = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut request = [0; 9];
        stream.read_exact(&mut request).unwrap();
        stream.write_all(b"ok").unwrap();
        request
    });

    let reply = Hyprland(path.clone()).ask("j/clients").unwrap();

    assert_eq!(reply, "ok");
    assert_eq!(&server.join().unwrap(), b"j/clients");
    let _ = std::fs::remove_file(path);
}
