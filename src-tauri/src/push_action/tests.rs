//! A press against a scripted server.

use std::{
    io::{Read, Write},
    net::TcpListener,
    path::PathBuf,
    sync::{Arc, Mutex},
};

use super::*;

const TOKEN: &str = "secret-device-token";

/// What the server does with one `POST /push/actions`.
#[derive(Clone, Copy)]
enum Reply {
    /// Answers with this status and body.
    With(u16, &'static str),
    /// Closes the connection without answering.
    Drop,
}

const DONE: Reply = Reply::With(200, r#"{"outcome":"done","note":null}"#);

/// A server that answers `/health` and then each press with the next of `replies`, keeping the
/// presses it got.
fn serve(api_version: u32, replies: Vec<Reply>) -> (String, Arc<Mutex<Vec<String>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a port");
    let url = format!("http://{}", listener.local_addr().expect("an address"));
    let presses = Arc::new(Mutex::new(Vec::new()));
    let kept = Arc::clone(&presses);
    std::thread::spawn(move || {
        let mut replies = replies.into_iter();
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { return };
            let request = read_request(&mut stream);
            let reply = if request.starts_with("GET /health") {
                let health =
                    format!(r#"{{"api_version":{api_version},"version":"1","commit":"c"}}"#);
                answer(&mut stream, 200, &health);
                continue;
            } else {
                kept.lock().expect("the lock").push(request);
                replies.next().unwrap_or(Reply::Drop)
            };
            if let Reply::With(status, body) = reply {
                answer(&mut stream, status, body);
            }
        }
    });
    (url, presses)
}

fn read_request(stream: &mut std::net::TcpStream) -> String {
    let mut request = Vec::new();
    let mut chunk = [0u8; 1024];
    loop {
        let read = stream.read(&mut chunk).unwrap_or(0);
        request.extend_from_slice(&chunk[..read]);
        let text = String::from_utf8_lossy(&request).into_owned();
        let Some((head, body)) = text.split_once("\r\n\r\n") else {
            if read == 0 {
                return text;
            }
            continue;
        };
        let length = head
            .to_ascii_lowercase()
            .lines()
            .find_map(|line| line.strip_prefix("content-length:")?.trim().parse().ok())
            .unwrap_or(0);
        if body.len() >= length || read == 0 {
            return text;
        }
    }
}

fn answer(stream: &mut std::net::TcpStream, status: u16, body: &str) {
    let _ = write!(
        stream,
        "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
}

/// An app data directory connected to `url`.
fn connected(url: &str, token: Option<&str>) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("arlesh-press-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).expect("a directory");
    settings::write(
        &dir,
        &Mode::Client {
            url: url.to_owned(),
            token_in_file: true,
        },
    )
    .expect("the setting");
    if let Some(token) = token {
        vault::store(&dir, url, token, true).expect("the token");
    }
    dir
}

const PRESS: &str = r#"{"key":"overdue:4","action":"done","basis":"abc","request_id":"0190b3c2-1111-7000-8000-000000000001"}"#;

fn quick() -> Limits {
    Limits {
        attempt: Duration::from_secs(5),
        pauses: [Duration::from_millis(1), Duration::from_millis(1)],
    }
}

/// Presses once against a server giving `replies`, and says what came back and how many presses
/// reached it.
fn press_against(replies: Vec<Reply>) -> (String, usize) {
    let (url, presses) = serve(arlesh_backend::http::API_VERSION, replies);
    let answer = send_blocking(&connected(&url, Some(TOKEN)), PRESS, quick());
    let sent = presses.lock().expect("the lock").len();
    (answer, sent)
}

fn refusal(status: u16, body: &'static str) -> Reply {
    Reply::With(status, body)
}

#[test]
fn a_press_sends_the_token_the_basis_and_its_id_and_answers_the_outcome() {
    let (url, presses) = serve(arlesh_backend::http::API_VERSION, vec![DONE]);

    let answer = send_blocking(&connected(&url, Some(TOKEN)), PRESS, quick());

    assert!(answer.contains(r#""outcome":"done""#), "{answer}");
    let request = presses.lock().expect("the lock")[0].clone();
    assert!(request.starts_with("POST /push/actions"), "{request}");
    assert!(request.contains(&format!("Bearer {TOKEN}")));
    assert!(request
        .to_ascii_lowercase()
        .contains("x-arlesh-request-id: 0190b3c2-1111-7000-8000-000000000001"));
    assert!(request.contains(r#""basis":"abc""#));
}

#[test]
fn a_dropped_connection_is_tried_again() {
    let (answer, sent) = press_against(vec![Reply::Drop, DONE]);

    assert!(answer.contains(r#""outcome":"done""#), "{answer}");
    assert_eq!(sent, 2);
}

#[test]
fn a_server_that_never_answers_is_tried_three_times() {
    let (answer, sent) = press_against(Vec::new());

    assert_eq!(answer, r#"{"outcome":"not_reached"}"#);
    assert_eq!(sent, 3);
}

#[test]
fn a_server_that_fails_is_tried_three_times() {
    let failing = refusal(500, r#"{"kind":"internal","message":"boom"}"#);

    let (answer, sent) = press_against(vec![failing, failing, failing]);

    assert_eq!(answer, r#"{"outcome":"failed"}"#);
    assert_eq!(sent, 3);
}

#[test]
fn a_refused_request_is_not_sent_again() {
    let cases = [
        (
            refusal(
                401,
                r#"{"kind":"not_permitted","message":"no","details":{"reason":"bad_token"}}"#,
            ),
            "signed_out",
        ),
        (
            refusal(
                404,
                r#"{"kind":"not_found","message":"no","details":{"reason":"unknown_route"}}"#,
            ),
            "server_too_old",
        ),
        (
            refusal(
                400,
                r#"{"kind":"invalid_request","message":"secret-device-token"}"#,
            ),
            "rejected",
        ),
    ];
    for (reply, outcome) in cases {
        let (answer, sent) = press_against(vec![reply, DONE]);

        assert_eq!(answer, format!(r#"{{"outcome":"{outcome}"}}"#));
        assert_eq!(sent, 1, "{outcome}");
    }
}

#[test]
fn a_newer_server_is_not_written_to() {
    let (url, presses) = serve(arlesh_backend::http::API_VERSION + 1, vec![DONE]);

    let answer = send_blocking(&connected(&url, Some(TOKEN)), PRESS, quick());

    assert_eq!(answer, r#"{"outcome":"app_too_old"}"#);
    assert!(presses.lock().expect("the lock").is_empty());
}

#[test]
fn without_a_token_nothing_is_sent() {
    let (url, presses) = serve(arlesh_backend::http::API_VERSION, vec![DONE]);

    let answer = send_blocking(&connected(&url, None), PRESS, quick());

    assert_eq!(answer, r#"{"outcome":"signed_out"}"#);
    assert!(presses.lock().expect("the lock").is_empty());
}

#[test]
fn a_press_that_cannot_be_read_and_a_panic_are_failures() {
    let dir = connected("http://127.0.0.1:1", Some(TOKEN));

    assert_eq!(send_blocking(&dir, "{", quick()), r#"{"outcome":"failed"}"#);
    assert_eq!(
        guarded(|| panic!("a certificate verifier with no context")),
        Answer::Failed(Failure::Failed)
    );
}

#[test]
fn ask_later_goes_to_the_reminders() {
    let (url, presses) = serve(arlesh_backend::http::API_VERSION, vec![DONE]);
    let press = PRESS
        .replace("overdue:4", "commitment:4")
        .replace(r#""action":"done""#, r#""action":"ask_later""#);

    send_blocking(&connected(&url, Some(TOKEN)), &press, quick());

    let request = presses.lock().expect("the lock")[0].clone();
    assert!(request.starts_with("POST /push/reminders"), "{request}");
    assert!(request.ends_with(r#"{"key":"commitment:4"}"#), "{request}");
}

#[test]
fn ask_later_says_the_snooze_time() {
    let (url, presses) = serve(arlesh_backend::http::API_VERSION, vec![DONE]);
    let press = PRESS.replace("overdue:4", "commitment:4").replace(
        r#""action":"done""#,
        r#""action":"ask_later","snooze_minutes":5"#,
    );

    send_blocking(&connected(&url, Some(TOKEN)), &press, quick());

    let request = presses.lock().expect("the lock")[0].clone();
    assert!(
        request.ends_with(r#"{"key":"commitment:4","minutes":5}"#),
        "{request}"
    );
}

#[test]
fn undo_goes_to_its_own_route_with_the_step_and_reads_the_answer() {
    let (url, presses) = serve(
        arlesh_backend::http::API_VERSION,
        vec![Reply::With(200, r#"{"outcome":"stale"}"#)],
    );
    let press = r#"{"key":"overdue:4","action":"undo","step":"abc","request_id":"r"}"#;

    let answer = send_blocking(&connected(&url, Some(TOKEN)), press, quick());

    assert!(answer.contains(r#""outcome":"stale""#), "{answer}");
    let request = presses.lock().expect("the lock")[0].clone();
    assert!(request.starts_with("POST /push/undo"), "{request}");
    assert!(
        request.ends_with(r#"{"key":"overdue:4","step":"abc"}"#),
        "{request}"
    );
}

#[test]
fn restore_says_what_the_phone_still_has() {
    let (url, presses) = serve(
        arlesh_backend::http::API_VERSION,
        vec![Reply::With(204, "")],
    );
    let press = r#"{"action":"restore","kept":["progress:4"],"request_id":"r"}"#;

    let answer = send_blocking(&connected(&url, Some(TOKEN)), press, quick());

    assert_eq!(answer, r#"{"outcome":"restoring"}"#);
    let request = presses.lock().expect("the lock")[0].clone();
    assert!(request.starts_with("POST /push/restore"), "{request}");
    assert!(request.ends_with(r#"{"kept":["progress:4"]}"#), "{request}");
}
