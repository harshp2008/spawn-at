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

fn run(d: &FlashWatchDir, action: FlashWatchCommands) -> String {
    run_with(
        d,
        FlashWatchArgs {
            action: Some(action),
        },
        // Well after the pending spawns' time, so one without a result becomes no_result.
        1_766_680_000_000 + PENDING_GRACE_MS * 10,
    )
    .unwrap()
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
        "Nothing is sent anywhere",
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
    assert!(out.contains("Nothing is ever sent"));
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
    assert!(out.contains("The flash watch is on (notice version 1"));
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
    assert_eq!(del, "Deleted 1 records and every waiting result.\n");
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
    let out = run_with(&d, FlashWatchArgs { action: None }, 0).unwrap();
    assert!(out.starts_with("The flash watch is off"));
}
