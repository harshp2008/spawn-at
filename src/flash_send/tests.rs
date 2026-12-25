use super::*;
use spawn_at_core::flash_send::MAX_PER_RUN;
use spawn_at_core::flash_watch::{Machine, SpawnContext};
use std::cell::RefCell;
use std::os::unix::fs::PermissionsExt;
use std::sync::atomic::{AtomicU32, Ordering};

// The flash watch's files, in a temporary folder per test (never the real ~/.local/state). No
// test sends anything off this computer: the transport is a fake, or curl to 127.0.0.1.

static N: AtomicU32 = AtomicU32::new(0);

struct Tmp(PathBuf);
impl Tmp {
    fn new(tag: &str) -> Self {
        let p = std::env::temp_dir().join(format!(
            "spawn-at-fs-{tag}-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::SeqCst)
        ));
        let _ = fs::remove_dir_all(&p);
        fs::create_dir_all(&p).unwrap();
        Tmp(p)
    }
    fn dir(&self) -> FlashWatchDir {
        FlashWatchDir {
            root: self.0.join("state/spawn-at/flash-watch"),
        }
    }
}
impl Drop for Tmp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

const RESULT_FLASH: &str = include_str!("../../tests/fixtures/flash_watch/result_flash.json");
const NOW: u64 = 1_766_690_000_000;

fn ep() -> Endpoint {
    endpoint_from(Some("127.0.0.1:8080"), Some("demo-spawn-at-test"))
        .unwrap()
        .unwrap()
}

/// A folder with the watch on, sending on or off, and `n` finished watches collected into
/// records (and into the outbox when sending is on).
fn with_records(t: &Tmp, send: bool, n: usize) -> FlashWatchDir {
    let d = t.dir();
    d.turn_on().unwrap();
    if send {
        d.set_send(true).unwrap();
    }
    for i in 0..n {
        let key = format!("fw-77-{i}");
        d.write_pending(&SpawnContext {
            key: key.clone(),
            unix_ms: NOW - 1000,
            app: "/opt/private/my-tool".to_string(),
            spawn_at_version: "DEV BUILD".to_string(),
            backend: "gnome".to_string(),
            requested_size: None,
            anchor: None,
        })
        .unwrap();
        fs::create_dir_all(d.results_dir()).unwrap();
        fs::write(
            d.results_dir().join(format!("{key}.json")),
            RESULT_FLASH.replace("fw-4242-1766680000000", &key),
        )
        .unwrap();
    }
    let c = d.collect(NOW, &Machine::default);
    assert_eq!(c.with_result, n);
    d
}

/// A fake transport that answers each call with the next status and remembers what was posted.
struct Fake {
    answers: RefCell<Vec<u16>>,
    calls: RefCell<Vec<(String, serde_json::Value)>>,
}
impl Fake {
    fn new(answers: &[u16]) -> Self {
        Fake {
            answers: RefCell::new(answers.iter().rev().copied().collect()),
            calls: RefCell::new(Vec::new()),
        }
    }
    fn post(&self, url: &str, body: &str) -> Answer {
        self.calls
            .borrow_mut()
            .push((url.to_string(), serde_json::from_str(body).unwrap()));
        let status = self.answers.borrow_mut().pop().unwrap_or(200);
        Answer {
            status,
            body: String::new(),
        }
    }
}

#[test]
fn test_records_are_queued_only_while_sending_is_on() {
    let t = Tmp::new("queue-off");
    let d = with_records(&t, false, 2);
    assert_eq!(d.records().len(), 2);
    assert!(d.outbox_files().is_empty(), "the watch alone sends nothing");
    assert!(
        d.existing_install_id().is_none(),
        "no install id without sending"
    );

    let t = Tmp::new("queue-on");
    let d = with_records(&t, true, 2);
    let files = d.outbox_files();
    assert_eq!(files.len(), 2);
    assert_eq!(
        fs::metadata(&files[0]).unwrap().permissions().mode() & 0o777,
        0o600
    );
    let text = fs::read_to_string(&files[0]).unwrap();
    let up: Upload = serde_json::from_str(&text).unwrap();
    assert_eq!(up.app, "other", "a private program name is not sent");
    assert!(!text.contains("my-tool") && !text.contains("/opt") && !text.contains("fw-77"));
    assert_eq!(up.install_id, d.existing_install_id().unwrap());
    assert!(files[0].to_string_lossy().contains(&up.record_id));
}

#[test]
fn test_a_sent_upload_leaves_the_outbox_and_is_counted() {
    let t = Tmp::new("sent");
    let d = with_records(&t, true, 2);
    let fake = Fake::new(&[200, 200]);
    let rep = send_pending(&d, &ep(), NOW, MAX_PER_RUN, &|u, b| fake.post(u, b)).unwrap();
    assert_eq!((rep.sent, rep.waiting, rep.rejected), (2, 0, 0));
    let calls = fake.calls.borrow();
    assert_eq!(calls.len(), 2);
    assert_eq!(
        calls[0].0,
        "http://127.0.0.1:8080/v1/projects/demo-spawn-at-test/databases/(default)/documents:commit"
    );
    let w = &calls[0].1["writes"][0];
    assert_eq!(w["currentDocument"]["exists"], false);
    let name = w["update"]["name"].as_str().unwrap();
    let rid = w["update"]["fields"]["record_id"]["stringValue"]
        .as_str()
        .unwrap();
    assert!(name.ends_with(&format!("/flash_records/{rid}")), "{name}");
    // The sent document is the envelope plus one detail string, the shape the rules accept.
    let f = w["update"]["fields"].as_object().unwrap();
    assert_eq!(f.len(), spawn_at_core::flash_send::ENVELOPE.len() + 1);
    let detail: serde_json::Value =
        serde_json::from_str(f["detail"]["stringValue"].as_str().unwrap()).unwrap();
    assert!(detail["moment"].is_object() && detail["machine"].is_object());
    let s = d.sender_state();
    assert_eq!(
        (s.sent_total, s.failures, s.last_ok_unix_ms),
        (2, 0, Some(NOW))
    );
}

#[test]
fn test_already_there_counts_as_sent_and_refused_is_dropped() {
    let t = Tmp::new("409-403");
    let d = with_records(&t, true, 3);
    let fake = Fake::new(&[409, 403, 400]);
    let rep = send_pending(&d, &ep(), NOW, MAX_PER_RUN, &|u, b| fake.post(u, b)).unwrap();
    assert_eq!((rep.already_there, rep.rejected, rep.waiting), (1, 2, 0));
    let s = d.sender_state();
    assert_eq!((s.sent_total, s.rejected_total), (1, 2));
    assert_eq!(s.last_error.as_deref(), Some("refused: HTTP 400"));
    assert_eq!(s.failures, 0, "the server answered: no backoff");
}

#[test]
fn test_no_network_keeps_the_uploads_and_backs_off() {
    let t = Tmp::new("retry");
    let d = with_records(&t, true, 3);
    let fake = Fake::new(&[0, 0]);
    let rep = send_pending(&d, &ep(), NOW, MAX_PER_RUN, &|u, b| fake.post(u, b)).unwrap();
    assert_eq!(
        fake.calls.borrow().len(),
        1,
        "the first failure stops the run"
    );
    assert_eq!((rep.sent, rep.waiting), (0, 3));
    assert_eq!(rep.retry_reason.as_deref(), Some("no answer"));
    let s = d.sender_state();
    assert_eq!((s.failures, s.next_attempt_unix_ms), (1, NOW + 60_000));
    assert!(!should_start_now(&d, NOW + 59_999));
    assert!(should_start_now(&d, NOW + 60_000));
    send_pending(&d, &ep(), NOW, MAX_PER_RUN, &|u, b| fake.post(u, b)).unwrap();
    assert_eq!(d.sender_state().next_attempt_unix_ms, NOW + 120_000);
    // Back online: the backoff resets.
    let ok = Fake::new(&[200, 200, 200]);
    let rep = send_pending(&d, &ep(), NOW, MAX_PER_RUN, &|u, b| ok.post(u, b)).unwrap();
    assert_eq!(rep.sent, 3);
    assert_eq!(d.sender_state().failures, 0);
}

fn should_start_now(d: &FlashWatchDir, now: u64) -> bool {
    spawn_at_core::flash_send::should_start(d.outbox_files().len(), &d.sender_state(), now)
}

#[test]
fn test_one_run_sends_at_most_max_uploads() {
    let t = Tmp::new("max");
    let d = with_records(&t, true, 5);
    let fake = Fake::new(&[]);
    let rep = send_pending(&d, &ep(), NOW, 2, &|u, b| fake.post(u, b)).unwrap();
    assert_eq!((rep.sent, rep.waiting), (2, 3));
}

#[test]
fn test_nothing_is_sent_after_sending_is_turned_off() {
    let t = Tmp::new("off");
    let d = with_records(&t, true, 2);
    let fake = Fake::new(&[]);
    // A consent changed by hand to "no" with the uploads still there: still nothing is sent.
    let mut c = d.consent().unwrap();
    c.send = false;
    d.store_consent(&c).unwrap();
    let rep = send_pending(&d, &ep(), NOW, MAX_PER_RUN, &|u, b| fake.post(u, b)).unwrap();
    assert_eq!((rep.sent, rep.waiting), (0, 2));
    assert!(fake.calls.borrow().is_empty());
    // `send off` drops them; the local records stay.
    d.set_send(true).unwrap();
    d.set_send(false).unwrap();
    assert!(d.outbox_files().is_empty());
    assert_eq!(d.records().len(), 2);
    // Watch off also stops sending and drops the outbox.
    let t = Tmp::new("watch-off");
    let d = with_records(&t, true, 1);
    d.turn_off().unwrap();
    assert!(d.outbox_files().is_empty());
    assert!(!d.consent().unwrap().send);
    // Delete drops the outbox too, and keeps the install id.
    let t = Tmp::new("delete");
    let d = with_records(&t, true, 1);
    let iid = d.existing_install_id().unwrap();
    d.delete_data().unwrap();
    assert!(d.outbox_files().is_empty());
    assert_eq!(d.existing_install_id(), Some(iid));
}

#[test]
fn test_sending_on_needs_the_watch_on_and_on_again_keeps_it() {
    let t = Tmp::new("setsend");
    let d = t.dir();
    assert!(d.set_send(true).is_err(), "watch off: refused");
    assert!(d.set_send(false).is_ok(), "turning off what is off is fine");
    d.turn_on().unwrap();
    let c = d.set_send(true).unwrap();
    assert!(c.is_sending() && c.send_since_unix_ms.is_some());
    // `flash-watch on` again (or install asking again) does not drop the yes to sending.
    assert!(d.turn_on().unwrap().send);
    d.turn_off().unwrap();
    assert!(
        !d.turn_on().unwrap().send,
        "after off, sending needs its own yes again"
    );
}

#[test]
fn test_a_second_sender_waits_for_the_lock() {
    let t = Tmp::new("lock");
    let d = with_records(&t, true, 1);
    let held = take_lock(&d).unwrap().expect("first takes it");
    let fake = Fake::new(&[]);
    let rep = send_pending(&d, &ep(), NOW, MAX_PER_RUN, &|u, b| fake.post(u, b)).unwrap();
    assert!(rep.locked);
    assert!(fake.calls.borrow().is_empty());
    drop(held);
    let rep = send_pending(&d, &ep(), NOW, MAX_PER_RUN, &|u, b| fake.post(u, b)).unwrap();
    assert_eq!(rep.sent, 1);
}

#[test]
fn test_the_outbox_keeps_the_newest_two_hundred() {
    let t = Tmp::new("cap");
    let d = with_records(&t, true, 0);
    let recs = with_records(&Tmp::new("cap-src"), false, 1).records();
    for i in 0..(MAX_OUTBOX as u64 + 5) {
        d.queue_uploads(&recs, NOW + i).unwrap();
    }
    let files = d.outbox_files();
    assert_eq!(files.len(), MAX_OUTBOX);
    let first = files[0].file_name().unwrap().to_string_lossy().into_owned();
    assert!(first.starts_with(&format!("{:013}-", NOW + 5)), "{first}");
}

#[test]
fn test_forget_asks_for_deletion_then_makes_a_new_install_id() {
    let t = Tmp::new("forget");
    let d = t.dir();
    let fake = Fake::new(&[]);
    assert_eq!(forget(&d, &ep(), NOW, &|u, b| fake.post(u, b)), Ok(None));
    assert!(fake.calls.borrow().is_empty(), "never sent: nothing to ask");

    let d = with_records(&t, true, 1);
    let old = d.existing_install_id().unwrap();
    let down = Fake::new(&[503]);
    let err = forget(&d, &ep(), NOW, &|u, b| down.post(u, b)).unwrap_err();
    assert!(err.contains(&old), "the error names the id: {err}");
    assert_eq!(
        d.existing_install_id().as_deref(),
        Some(old.as_str()),
        "kept on failure"
    );
    assert_eq!(d.outbox_files().len(), 1);

    let ok = Fake::new(&[200]);
    assert_eq!(
        forget(&d, &ep(), NOW, &|u, b| ok.post(u, b)),
        Ok(Some(old.clone()))
    );
    let calls = ok.calls.borrow();
    let w = &calls[0].1["writes"][0];
    assert!(w["update"]["name"]
        .as_str()
        .unwrap()
        .ends_with(&format!("/deletion_requests/{old}")));
    assert_eq!(
        w["update"]["fields"]["install_id"]["stringValue"],
        old.as_str()
    );
    assert!(d.existing_install_id().is_none());
    assert!(d.outbox_files().is_empty());
    assert_ne!(
        d.install_id().unwrap(),
        old,
        "the next upload gets a new id"
    );
}

#[test]
fn test_the_background_sender_starts_only_when_it_has_work() {
    let t = Tmp::new("bg");
    let d = t.dir();
    let exe = Path::new("/bin/true");
    assert!(!maybe_start_background_with(&d, NOW, exe), "watch off");
    let d = with_records(&t, false, 1);
    assert!(!maybe_start_background_with(&d, NOW, exe), "sending off");
    let t2 = Tmp::new("bg2");
    let d = with_records(&t2, true, 0);
    assert!(!maybe_start_background_with(&d, NOW, exe), "nothing waits");
    let d = with_records(&t2, true, 1);
    d.store_sender_state(&SenderState {
        next_attempt_unix_ms: NOW + 1,
        ..Default::default()
    })
    .unwrap();
    assert!(
        !maybe_start_background_with(&d, NOW, exe),
        "backoff not over"
    );
    assert!(
        maybe_start_background_with(&d, NOW + 1, exe),
        "work and no backoff"
    );
}

#[test]
fn test_random_ids_are_hex_and_differ() {
    let a = random_id().unwrap();
    let b = random_id().unwrap();
    assert!(is_hex_id(&a) && is_hex_id(&b));
    assert_ne!(a, b);
}

/// One HTTP request read from a local socket: the request line and the body.
fn serve_once(status: &str, reply: &'static str) -> (String, std::thread::JoinHandle<String>) {
    use std::io::{BufRead, BufReader, Write};
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    let status = status.to_string();
    let h = std::thread::spawn(move || {
        let (s, _) = l.accept().unwrap();
        let mut r = BufReader::new(s.try_clone().unwrap());
        let mut first = String::new();
        r.read_line(&mut first).unwrap();
        let mut len = 0usize;
        loop {
            let mut line = String::new();
            r.read_line(&mut line).unwrap();
            if line == "\r\n" {
                break;
            }
            if let Some(v) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                len = v.trim().parse().unwrap();
            }
        }
        let mut body = vec![0u8; len];
        std::io::Read::read_exact(&mut r, &mut body).unwrap();
        let mut s = s;
        write!(
            s,
            "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{reply}",
            reply.len()
        )
        .unwrap();
        format!("{}{}", first.trim_end(), String::from_utf8(body).unwrap())
    });
    (format!("http://127.0.0.1:{port}/v1/x:commit"), h)
}

#[test]
fn test_curl_posts_the_body_and_reads_the_status() {
    let (url, h) = serve_once("409 Conflict", r#"{"error":{"status":"ALREADY_EXISTS"}}"#);
    let a = curl_post(&url, r#"{"writes":[]}"#);
    assert_eq!(a.status, 409);
    assert_eq!(a.body, r#"{"error":{"status":"ALREADY_EXISTS"}}"#);
    assert_eq!(
        h.join().unwrap(),
        r#"POST /v1/x:commit HTTP/1.1{"writes":[]}"#
    );
    let (url, h) = serve_once("200 OK", "{}");
    assert_eq!(curl_post(&url, "{}").status, 200);
    h.join().unwrap();
}

#[test]
fn test_curl_refuses_plain_http_to_another_host_and_reports_no_answer() {
    // --proto =https refuses before any connection, so this sends nothing anywhere.
    let a = curl_post("http://example.invalid/v1/x:commit", "{}");
    assert_eq!(a.status, 0);
    // Nothing listens on this port: no answer.
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    drop(l);
    assert_eq!(
        curl_post(&format!("http://127.0.0.1:{port}/x"), "{}").status,
        0
    );
}
