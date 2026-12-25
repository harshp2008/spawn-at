use super::*;
use crate::flash_watch::FlashWatchDir;
use spawn_at_core::flash_watch::{SpawnContext, PENDING_GRACE_MS};
use std::fs;
use std::path::PathBuf;

// `spawn-at flash-watch` against a temporary folder (never the real ~/.local/state).

struct Tmp(PathBuf);
impl Drop for Tmp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn tmp(tag: &str) -> (Tmp, FlashWatchDir) {
    let p = std::env::temp_dir().join(format!("spawn-at-fwcmd-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&p);
    fs::create_dir_all(&p).unwrap();
    let d = FlashWatchDir {
        root: p.join("flash-watch"),
    };
    (Tmp(p), d)
}

/// Well after the pending spawns' time, so one without a result becomes no_result.
const NOW: u64 = 1_766_680_000_000 + PENDING_GRACE_MS * 10;

fn never_post(_: &str, _: &str) -> Answer {
    panic!("this test must not send");
}

/// A build with no project to send to (the state of this branch), and a transport that fails
/// the test if it is called.
fn no_endpoint() -> SendEnv<'static> {
    SendEnv {
        endpoint: Ok(None),
        post: &never_post,
    }
}

fn run(d: &FlashWatchDir, action: FlashWatchCommands) -> String {
    run_env(d, action, &no_endpoint()).unwrap()
}

fn run_env(d: &FlashWatchDir, action: FlashWatchCommands, env: &SendEnv) -> Result<String, String> {
    run_with(
        d,
        FlashWatchArgs {
            action: Some(action),
        },
        NOW,
        env,
    )
}

const RESULT_FLASH: &str = include_str!("../../../tests/fixtures/flash_watch/result_flash.json");

fn pending(d: &FlashWatchDir, key: &str, app: &str) {
    d.write_pending(&SpawnContext {
        key: key.to_string(),
        unix_ms: 1_766_680_000_000,
        app: app.to_string(),
        spawn_at_version: "DEV BUILD".to_string(),
        backend: "GNOME Wayland".to_string(),
        requested_size: Some((1100, 760)),
        anchor: None,
    })
    .unwrap();
}

#[test]
fn test_the_notice_names_what_is_recorded_and_what_never_is() {
    for must in [
        "off unless you turn",
        "program's file name",
        "spawn-at version",
        "load, CPU and memory pressure",
        "CPU model",
        "RAM, swap",
        "graphics chips",
        "never records: screenshots",
        "window titles",
        "arguments or paths",
        "sent nowhere unless you also turn on sending",
        "spawn-at flash-watch send on",
        "spawn-at flash-watch off",
        "spawn-at flash-watch delete",
    ] {
        assert!(NOTICE.contains(must), "notice lacks {must:?}");
    }
    for line in NOTICE.lines() {
        assert!(line.chars().count() <= 76, "notice line too long: {line}");
    }
}

#[test]
fn test_status_is_off_by_default_and_says_nothing_is_sent() {
    let (_t, d) = tmp("status");
    let out = run(&d, FlashWatchCommands::Status);
    assert!(
        out.starts_with("The flash watch is off (the default)."),
        "{out}"
    );
    assert!(out.contains("Records: 0"));
    assert!(out.contains("Sending: off, nothing is sent"), "{out}");
    assert!(
        !d.root.join("consent.json").exists(),
        "status writes no choice"
    );
}

#[test]
fn test_on_prints_the_notice_then_turns_on_off_keeps_records_delete_removes_them() {
    let (_t, d) = tmp("onoff");
    let out = run(&d, FlashWatchCommands::On);
    assert!(out.starts_with(NOTICE));
    assert!(
        out.contains("The flash watch is on (notice version 2"),
        "{out}"
    );
    assert!(d.is_on());

    pending(&d, "fw-4242-1766680000000", "google-chrome");
    fs::create_dir_all(d.results_dir()).unwrap();
    fs::write(
        d.results_dir().join("fw-4242-1766680000000.json"),
        RESULT_FLASH,
    )
    .unwrap();
    let status = run(&d, FlashWatchCommands::Status);
    assert!(status.starts_with("The flash watch is on"), "{status}");
    assert!(status.contains("Records: 1 (1 flash, 0 clean"), "{status}");

    let off = run(&d, FlashWatchCommands::Off { delete: false });
    assert!(off.contains("1 records are kept"), "{off}");
    assert!(!d.is_on());
    assert_eq!(d.records().len(), 1);

    let del = run(&d, FlashWatchCommands::Delete);
    assert_eq!(
        del,
        "Deleted 1 records, every waiting result and every record not sent yet.\n"
    );
    assert!(d.records().is_empty());
}

#[test]
fn test_off_with_delete_removes_everything_recorded() {
    let (_t, d) = tmp("offdel");
    run(&d, FlashWatchCommands::On);
    pending(&d, "fw-1", "eog");
    run(&d, FlashWatchCommands::Status); // older than the grace time: a no_result record
    assert_eq!(d.records().len(), 1);
    let out = run(&d, FlashWatchCommands::Off { delete: true });
    assert!(out.contains("Everything it recorded is deleted"));
    assert!(d.records().is_empty());
}

#[test]
fn test_list_labels_guesses_and_json_is_exactly_the_stored_lines() {
    let (_t, d) = tmp("list");
    run(&d, FlashWatchCommands::On);
    pending(&d, "fw-4242-1766680000000", "google-chrome");
    fs::create_dir_all(d.results_dir()).unwrap();
    fs::write(
        d.results_dir().join("fw-4242-1766680000000.json"),
        RESULT_FLASH,
    )
    .unwrap();
    pending(&d, "fw-2", "eog");

    let text = run(
        &d,
        FlashWatchCommands::List {
            json: false,
            last: 0,
        },
    );
    assert!(text.contains("google-chrome"));
    assert!(
        text.contains("flash 100.0% of the window (large) at 0 ms"),
        "{text}"
    );
    assert!(text.contains("GUESS: an X11 app showed an empty"), "{text}");
    assert!(text.contains("eog"));
    assert!(text.contains("no_result"));

    let json = run(
        &d,
        FlashWatchCommands::List {
            json: true,
            last: 0,
        },
    );
    let stored = fs::read_to_string(d.records_path()).unwrap();
    assert_eq!(json, stored);

    let last1 = run(
        &d,
        FlashWatchCommands::List {
            json: true,
            last: 1,
        },
    );
    assert_eq!(last1.lines().count(), 1);
}

#[test]
fn test_summary_counts_per_program_and_overall() {
    let (_t, d) = tmp("summary");
    run(&d, FlashWatchCommands::On);
    pending(&d, "fw-4242-1766680000000", "google-chrome");
    fs::create_dir_all(d.results_dir()).unwrap();
    fs::write(
        d.results_dir().join("fw-4242-1766680000000.json"),
        RESULT_FLASH,
    )
    .unwrap();
    pending(&d, "fw-2", "eog");
    let out = run(&d, FlashWatchCommands::Summary);
    let row = |name: &str| {
        out.lines()
            .find(|l| l.starts_with(name))
            .unwrap()
            .split_whitespace()
            .skip(1)
            .map(|n| n.parse::<usize>().unwrap())
            .collect::<Vec<_>>()
    };
    // flash, clean, judged, unknown, no result
    assert_eq!(row("google-chrome"), vec![1, 0, 1, 0, 0]);
    assert_eq!(row("eog"), vec![0, 0, 0, 0, 1]);
    assert_eq!(row("all"), vec![1, 0, 1, 0, 1]);
}

#[test]
fn test_no_subcommand_is_status() {
    let (_t, d) = tmp("default");
    let out = run_with(&d, FlashWatchArgs { action: None }, 0, &no_endpoint()).unwrap();
    assert!(out.starts_with("The flash watch is off"));
}

fn send(action: FlashSendCommands) -> FlashWatchCommands {
    FlashWatchCommands::Send {
        action: Some(action),
    }
}

/// An emulator endpoint and a transport that answers 200 and keeps what was posted.
struct Emu {
    posts: std::cell::RefCell<Vec<serde_json::Value>>,
    status: u16,
}
impl Emu {
    fn new(status: u16) -> Self {
        Emu {
            posts: Default::default(),
            status,
        }
    }
    fn post(&self, _url: &str, body: &str) -> Answer {
        self.posts
            .borrow_mut()
            .push(serde_json::from_str(body).unwrap());
        Answer {
            status: self.status,
            body: String::new(),
        }
    }
}

fn emu_env<'a>(post: &'a dyn Fn(&str, &str) -> Answer) -> SendEnv<'a> {
    SendEnv {
        endpoint: spawn_at_core::flash_send::endpoint_from(Some("127.0.0.1:8080"), None),
        post,
    }
}

fn flash_result(d: &FlashWatchDir, key: &str) {
    fs::create_dir_all(d.results_dir()).unwrap();
    fs::write(
        d.results_dir().join(format!("{key}.json")),
        RESULT_FLASH.replace("fw-4242-1766680000000", key),
    )
    .unwrap();
}

#[test]
fn test_the_send_notice_names_every_field_sent_and_what_never_is() {
    for must in [
        "off unless you turn it on",
        "random record id",
        "random install id",
        "hour of the spawn",
        "spawn-at version",
        "only if it is a common one",
        "\"other\"",
        "size and corner",
        "load, CPU and memory pressure",
        "CPU model and count",
        "graphics chip",
        "GNOME version",
        "kind of any error",
        "never sends: screenshots",
        "window titles, app ids",
        "paths, arguments",
        "user name or the computer's name",
        "IP address",
        "Records made before you turn sending on are not sent",
        "spawn-at flash-watch send show",
        "spawn-at flash-watch send off",
        "spawn-at flash-watch forget",
    ] {
        assert!(SEND_NOTICE.contains(must), "send notice lacks {must:?}");
    }
    for line in SEND_NOTICE.lines() {
        assert!(line.chars().count() <= 76, "notice line too long: {line}");
    }
}

#[test]
fn test_a_build_without_a_project_cannot_turn_sending_on() {
    // This branch has no compiled-in project: send on, now and forget all refuse, and nothing
    // is posted (never_post would panic).
    let (_t, d) = tmp("noproj");
    run(&d, FlashWatchCommands::On);
    for action in [
        send(FlashSendCommands::On),
        send(FlashSendCommands::Now { background: false }),
        FlashWatchCommands::Forget,
    ] {
        let err = run_env(&d, action, &no_endpoint()).unwrap_err();
        assert_eq!(err, NO_ENDPOINT);
    }
    assert!(!d.consent().unwrap().send);
    let status = run(&d, send(FlashSendCommands::Status));
    assert!(status.contains("Sending is off (the default)"), "{status}");
    assert!(status.contains(NO_ENDPOINT), "{status}");
    // A bad emulator address is named, not used.
    let bad = SendEnv {
        endpoint: spawn_at_core::flash_send::endpoint_from(Some("10.1.2.3:8080"), None),
        post: &never_post,
    };
    let err = run_env(&d, send(FlashSendCommands::On), &bad).unwrap_err();
    assert!(err.contains("not a loopback address"), "{err}");
}

#[test]
fn test_send_on_prints_the_notice_and_needs_the_watch() {
    let (_t, d) = tmp("sendon");
    let emu = Emu::new(200);
    let post = |u: &str, b: &str| emu.post(u, b);
    let err = run_env(&d, send(FlashSendCommands::On), &emu_env(&post)).unwrap_err();
    assert!(err.contains("the flash watch is off"), "{err}");
    run(&d, FlashWatchCommands::On);
    let out = run_env(&d, send(FlashSendCommands::On), &emu_env(&post)).unwrap();
    assert!(out.starts_with(SEND_NOTICE));
    let iid = d.existing_install_id().unwrap();
    assert!(out.contains(&format!("Your install id is {iid}")), "{out}");
    assert!(out.contains("emulator at http://127.0.0.1:8080"), "{out}");
    assert!(
        emu.posts.borrow().is_empty(),
        "turning on sends nothing yet"
    );
    let st = run(&d, FlashWatchCommands::Status);
    assert!(st.contains("Sending: on, 0 records waiting"), "{st}");
}

#[test]
fn test_show_prints_what_waits_and_now_sends_it() {
    let (_t, d) = tmp("shownow");
    let emu = Emu::new(200);
    let post = |u: &str, b: &str| emu.post(u, b);
    let env = emu_env(&post);
    run(&d, FlashWatchCommands::On);
    // A record made before sending is on stays local.
    pending(&d, "fw-before", "google-chrome");
    flash_result(&d, "fw-before");
    run(&d, FlashWatchCommands::Status);
    run_env(&d, send(FlashSendCommands::On), &env).unwrap();
    pending(&d, "fw-after", "google-chrome");
    flash_result(&d, "fw-after");
    let show = run_env(&d, send(FlashSendCommands::Show), &env).unwrap();
    assert!(show.starts_with("1 records wait."), "{show}");
    assert!(show.contains("\"app\": \"google-chrome\""), "{show}");
    assert!(
        !show.contains("fw-after") && !show.contains("fw-before"),
        "{show}"
    );
    assert_eq!(d.records().len(), 2);

    let now = run_env(&d, send(FlashSendCommands::Now { background: false }), &env).unwrap();
    assert_eq!(
        now,
        "Sent 1 records (0 had already arrived). Refused by the server: 0. Still waiting: 0.\n"
    );
    assert_eq!(emu.posts.borrow().len(), 1);
    let status = run_env(&d, send(FlashSendCommands::Status), &env).unwrap();
    assert!(
        status.contains("Waiting: 0. Sent so far: 1. Refused by the server: 0."),
        "{status}"
    );
    assert!(status.contains("Last reached the server:"), "{status}");
}

#[test]
fn test_background_now_waits_for_the_backoff_and_prints_nothing() {
    let (_t, d) = tmp("bg");
    let down = Emu::new(503);
    let post = |u: &str, b: &str| down.post(u, b);
    let env = emu_env(&post);
    run(&d, FlashWatchCommands::On);
    run_env(&d, send(FlashSendCommands::On), &env).unwrap();
    pending(&d, "fw-1", "eog");
    flash_result(&d, "fw-1");
    run(&d, FlashWatchCommands::Status);
    let bg = send(FlashSendCommands::Now { background: true });
    assert_eq!(run_env(&d, bg.clone(), &env).unwrap(), "");
    assert_eq!(down.posts.borrow().len(), 1);
    // Inside the 1-minute backoff: no second try.
    assert_eq!(run_env(&d, bg, &env).unwrap(), "");
    assert_eq!(down.posts.borrow().len(), 1);
    let status = run_env(&d, send(FlashSendCommands::Status), &env).unwrap();
    assert!(status.contains("Last problem: HTTP 503"), "{status}");
    assert!(status.contains("Next try after"), "{status}");
    assert!(status.contains("Waiting: 1."), "{status}");
}

#[test]
fn test_send_off_and_forget() {
    let (_t, d) = tmp("forget");
    let emu = Emu::new(200);
    let post = |u: &str, b: &str| emu.post(u, b);
    let env = emu_env(&post);
    let out = run_env(&d, FlashWatchCommands::Forget, &env).unwrap();
    assert!(out.starts_with("Nothing was ever sent"), "{out}");
    run(&d, FlashWatchCommands::On);
    run_env(&d, send(FlashSendCommands::On), &env).unwrap();
    let iid = d.existing_install_id().unwrap();
    let off = run_env(&d, send(FlashSendCommands::Off), &env).unwrap();
    assert!(off.contains("Sending is off."), "{off}");
    assert!(off.contains("spawn-at flash-watch forget"), "{off}");
    let out = run_env(&d, FlashWatchCommands::Forget, &env).unwrap();
    assert!(out.contains(&format!("install id {iid}")), "{out}");
    let posts = emu.posts.borrow();
    assert_eq!(posts.len(), 1);
    assert!(posts[0]["writes"][0]["update"]["name"]
        .as_str()
        .unwrap()
        .ends_with(&format!("deletion_requests/{iid}")));
    assert!(d.existing_install_id().is_none());
}
