use std::cell::{Cell, RefCell};

use super::*;

/// A compositor that lists the window from its `listed_from`th listing and answers a dispatch with
/// `reply`. A dispatch it takes makes the window active; on each look numbered in `taken_on`,
/// something else has focus again, as when a notification center closes.
struct Fake {
    listed_from: usize,
    reply: &'static str,
    taken_on: &'static [usize],
    active: Cell<bool>,
    asked: RefCell<Vec<String>>,
}

impl Fake {
    fn count(&self, wanted: &str) -> usize {
        let asked = self.asked.borrow();
        asked.iter().filter(|each| each.starts_with(wanted)).count()
    }
}

impl Socket for Fake {
    fn ask(&self, request: &str) -> io::Result<String> {
        self.asked.borrow_mut().push(request.to_owned());
        match request {
            "j/clients" => {
                let ours = if self.count("j/clients") >= self.listed_from {
                    r#",{"address":"0xb","pid":7,"title":"Arlesh"}"#
                } else {
                    ""
                };
                Ok(format!(
                    r#"[{{"address":"0xa","pid":8,"title":"Arlesh"}}{ours}]"#
                ))
            }
            "j/activewindow" => {
                if self.taken_on.contains(&self.count("j/activewindow")) {
                    self.active.set(false);
                }
                let address = if self.active.get() { "0xb" } else { "0xa" };
                Ok(format!(r#"{{"address":"{address}"}}"#))
            }
            _ => {
                self.active.set(self.reply.trim() == "ok");
                Ok(self.reply.to_owned())
            }
        }
    }
}

fn fake(listed_from: usize, reply: &'static str) -> Fake {
    Fake {
        listed_from,
        reply,
        taken_on: &[],
        active: Cell::new(false),
        asked: RefCell::default(),
    }
}

#[test]
fn the_window_of_this_process_and_title_is_focused_by_its_address_then_left_alone() {
    let compositor = fake(1, "ok\n");

    focus(&compositor, 7, "Arlesh", || {}).unwrap();

    assert_eq!(
        compositor.asked.borrow()[2],
        r#"/dispatch hl.dsp.focus({ window = "address:0xb" })"#
    );
    assert_eq!(compositor.count("/dispatch"), 1);
    assert_eq!(compositor.count("j/activewindow"), 1 + SETTLED as usize);
}

#[test]
fn a_window_that_loses_focus_before_it_settles_is_asked_for_again() {
    let compositor = Fake {
        taken_on: &[4],
        ..fake(1, "ok")
    };

    focus(&compositor, 7, "Arlesh", || {}).unwrap();

    assert_eq!(compositor.count("/dispatch"), 2);
    assert!(compositor.active.get());
}

#[test]
fn a_window_not_yet_mapped_is_looked_for_again() {
    let compositor = fake(3, "ok");

    focus(&compositor, 7, "Arlesh", || {}).unwrap();

    assert_eq!(compositor.count("/dispatch"), 1);
}

#[test]
fn a_refusal_in_the_reply_and_a_window_never_listed_are_failures_after_a_bounded_time() {
    let refusing = fake(1, "warning: window not found");
    let refused = focus(&refusing, 7, "Arlesh", || {});
    let missing = focus(&fake(usize::MAX, "ok"), 7, "Arlesh", || {});

    assert_eq!(refused, Err("warning: window not found".to_owned()));
    assert_eq!(missing, Err("the window is not listed".to_owned()));
    assert_eq!(refusing.count("j/clients"), ATTEMPTS as usize);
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
