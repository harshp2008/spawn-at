use super::*;
use spawn_at_core::flash_watch::Moment;
use std::sync::atomic::{AtomicU32, Ordering};

// The flash watch's files, in a temporary folder per test (never the real ~/.local/state).

static N: AtomicU32 = AtomicU32::new(0);

struct Tmp(PathBuf);
impl Tmp {
    fn new(tag: &str) -> Self {
        let p = std::env::temp_dir().join(format!(
            "spawn-at-fw-{tag}-{}-{}",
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

fn ctx(key: &str, unix_ms: u64) -> SpawnContext {
    SpawnContext {
        key: key.to_string(),
        unix_ms,
        app: "eog".to_string(),
        spawn_at_version: "DEV BUILD".to_string(),
        backend: "gnome".to_string(),
        requested_size: None,
        anchor: None,
    }
}

fn machine() -> Machine {
    Machine {
        cpu_threads: Some(8),
        ..Default::default()
    }
}

fn mode(p: &Path) -> u32 {
    fs::metadata(p).unwrap().permissions().mode() & 0o777
}

#[test]
fn test_root_follows_the_xdg_state_rule() {
    assert_eq!(
        root_from(Some("/x/state".into()), Some("/home/u".into())),
        Some(PathBuf::from("/x/state/spawn-at/flash-watch"))
    );
    assert_eq!(
        root_from(Some("relative".into()), Some("/home/u".into())),
        Some(PathBuf::from("/home/u/.local/state/spawn-at/flash-watch"))
    );
    assert_eq!(root_from(None, Some("".into())), None);
    assert_eq!(root_from(None, None), None);
}

#[test]
fn test_app_name_is_the_file_name_only() {
    let v = |s: &[&str]| s.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    assert_eq!(
        app_name(&v(&[
            "/opt/google/chrome/chrome",
            "--profile",
            "/home/u/secret"
        ])),
        "chrome"
    );
    assert_eq!(
        app_name(&v(&["gnome-text-editor", "/home/u/diary.txt"])),
        "gnome-text-editor"
    );
    assert_eq!(app_name(&[]), "unknown");
}

#[test]
fn test_new_key_is_accepted_by_the_extensions_key_rule() {
    let k = new_key();
    assert!(k.starts_with("fw-"));
    assert!(k.len() <= 64);
    assert!(
        k.chars()
            .all(|c| c.is_ascii_alphanumeric() || "._-".contains(c)),
        "{k}"
    );
}

#[test]
fn test_off_by_default_on_writes_a_private_consent_off_removes_it() {
    let t = Tmp::new("consent");
    let d = t.dir();
    assert!(!d.is_on(), "no file: off");
    let c = d.turn_on().unwrap();
    assert!(c.is_on());
    assert!(d.is_on());
    assert_eq!(mode(&d.root), 0o700);
    assert_eq!(mode(&d.consent_path()), 0o600);
    d.turn_off().unwrap();
    assert!(!d.is_on());
    assert!(!d.consent().unwrap().enabled, "off is stored as a no");
    assert!(!d.should_ask(), "a stored no is not asked again");
    d.turn_off().unwrap(); // twice is fine
}

#[test]
fn test_install_asks_only_without_a_choice_or_after_a_yes_to_an_older_notice() {
    let t = Tmp::new("ask");
    let d = t.dir();
    assert!(d.should_ask());
    d.turn_on().unwrap();
    assert!(!d.should_ask());
    d.store_consent(&Consent {
        enabled: true,
        notice_version: NOTICE_VERSION - 1,
        since_unix_ms: 0,
        ..Default::default()
    })
    .unwrap();
    assert!(d.should_ask());
    d.store_consent(&Consent {
        enabled: false,
        notice_version: NOTICE_VERSION - 1,
        since_unix_ms: 0,
        ..Default::default()
    })
    .unwrap();
    assert!(!d.should_ask(), "an old no stays a no");
}

#[test]
fn test_a_consent_for_an_older_notice_counts_as_off() {
    let t = Tmp::new("oldnotice");
    let d = t.dir();
    d.turn_on().unwrap();
    fs::write(
        d.consent_path(),
        r#"{"enabled":true,"notice_version":0,"since_unix_ms":1}"#,
    )
    .unwrap();
    assert!(!d.is_on());
    fs::write(d.consent_path(), "not json").unwrap();
    assert!(!d.is_on());
}

#[test]
fn test_collect_joins_pending_and_result_and_removes_both() {
    let t = Tmp::new("join");
    let d = t.dir();
    let r: WatchResult = serde_json::from_str(RESULT_FLASH).unwrap();
    d.write_pending(&ctx(&r.key, 1_000)).unwrap();
    assert_eq!(
        mode(&d.pending_dir().join(format!("{}.json", r.key))),
        0o600
    );
    ensure_dir(&d.results_dir()).unwrap();
    fs::write(
        d.results_dir().join(format!("{}.json", r.key)),
        RESULT_FLASH,
    )
    .unwrap();

    let got = d.collect(2_000, &machine);
    assert_eq!(got.with_result, 1);
    assert_eq!(got.without_result, 0);
    let recs = d.records();
    assert_eq!(recs.len(), 1);
    assert_eq!(recs[0].verdict, "flash");
    assert_eq!(recs[0].app, "eog");
    assert_eq!(recs[0].machine.cpu_threads, Some(8));
    assert_eq!(recs[0].moment.load_1m, Some(2.31));
    assert!(json_files(&d.pending_dir()).is_empty());
    assert!(json_files(&d.results_dir()).is_empty());
    assert_eq!(mode(&d.records_path()), 0o600);
}

#[test]
fn test_a_pending_spawn_waits_for_its_result_then_becomes_no_result() {
    let t = Tmp::new("grace");
    let d = t.dir();
    d.write_pending(&ctx("fw-1-1", 10_000)).unwrap();
    let calls = std::cell::Cell::new(0);
    let m = || {
        calls.set(calls.get() + 1);
        machine()
    };
    assert_eq!(
        d.collect(10_000 + PENDING_GRACE_MS - 1, &m),
        Collected::default()
    );
    assert_eq!(calls.get(), 0, "no record, so the facts are not read");
    let got = d.collect(10_000 + PENDING_GRACE_MS, &m);
    assert_eq!(got.without_result, 1);
    assert_eq!(calls.get(), 1);
    let recs = d.records();
    assert_eq!(recs[0].verdict, "no_result");
    assert_eq!(recs[0].moment, Moment::default());
}

#[test]
fn test_unreadable_files_are_deleted_and_named() {
    let t = Tmp::new("bad");
    let d = t.dir();
    ensure_dir(&d.root).unwrap();
    ensure_dir(&d.pending_dir()).unwrap();
    fs::write(d.pending_dir().join("fw-bad.json"), "{").unwrap();
    d.write_pending(&ctx("fw-2", 0)).unwrap();
    ensure_dir(&d.results_dir()).unwrap();
    fs::write(d.results_dir().join("fw-2.json"), "not json").unwrap();
    let got = d.collect(1, &machine);
    assert_eq!(got.unreadable, 2, "{:?}", got.warnings);
    assert!(got.warnings.iter().any(|w| w.contains("fw-bad.json")));
    // the spawn with the broken result waits like one with no result yet
    assert_eq!(d.records().len(), 0);
    assert!(d.pending_dir().join("fw-2.json").exists());
}

#[test]
fn test_records_keep_only_the_newest_max_records() {
    let t = Tmp::new("cap");
    let d = t.dir();
    let base = merge(&ctx("k", 0), None, &machine());
    let many: Vec<Record> = (0..MAX_RECORDS + 5)
        .map(|i| Record {
            key: format!("k{i}"),
            ..base.clone()
        })
        .collect();
    d.append_records(&many).unwrap();
    let recs = d.records();
    assert_eq!(recs.len(), MAX_RECORDS);
    assert_eq!(recs[0].key, "k5");
    assert_eq!(recs.last().unwrap().key, format!("k{}", MAX_RECORDS + 4));
}

#[test]
fn test_delete_data_removes_records_pending_and_results_but_keeps_the_choice() {
    let t = Tmp::new("delete");
    let d = t.dir();
    d.turn_on().unwrap();
    d.write_pending(&ctx("fw-3", 0)).unwrap();
    d.collect(PENDING_GRACE_MS, &machine);
    ensure_dir(&d.results_dir()).unwrap();
    fs::write(d.results_dir().join("x.json"), "{}").unwrap();
    assert_eq!(d.records().len(), 1);
    d.delete_data().unwrap();
    assert!(d.records().is_empty());
    assert!(!d.pending_dir().exists());
    assert!(!d.results_dir().exists());
    assert!(d.is_on());
}

#[test]
fn test_turn_off_drops_pending_spawns_so_they_write_no_record() {
    let t = Tmp::new("offpending");
    let d = t.dir();
    d.turn_on().unwrap();
    d.write_pending(&ctx("fw-4", 0)).unwrap();
    d.turn_off().unwrap();
    assert_eq!(
        d.collect(PENDING_GRACE_MS * 2, &machine),
        Collected::default()
    );
    assert!(d.records().is_empty());
}

#[test]
fn test_machine_facts_from_a_fake_root() {
    let t = Tmp::new("machine");
    let r = &t.0;
    for (p, text) in [
        (
            "proc/cpuinfo",
            "processor\t: 0\nmodel name\t: Test CPU 9000\nprocessor\t: 1\n",
        ),
        (
            "proc/meminfo",
            "MemTotal:  8000000 kB\nSwapTotal: 2000000 kB\n",
        ),
        ("proc/sys/kernel/osrelease", "7.0.0-56-generic\n"),
        ("etc/os-release", "PRETTY_NAME=\"Ubuntu 26.04.1 LTS\"\n"),
        ("sys/class/drm/card0/device/vendor", "0x8086\n"),
        ("sys/class/drm/card0/device/device", "0x9b41\n"),
        ("sys/class/drm/card0-eDP-1/status", "connected\n"),
        ("drivers/i915/.keep", ""),
        ("sys/class/drm/card1/device/vendor", "0x10de\n"),
        ("sys/class/drm/card1/device/device", "0x1d13\n"),
        ("drivers/nvidia/.keep", ""),
        ("sys/module/nvidia/version", "580.196.07\n"),
    ] {
        let path = r.join(p);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    std::os::unix::fs::symlink(
        r.join("drivers/i915"),
        r.join("sys/class/drm/card0/device/driver"),
    )
    .unwrap();
    std::os::unix::fs::symlink(
        r.join("drivers/nvidia"),
        r.join("sys/class/drm/card1/device/driver"),
    )
    .unwrap();
    let m = gather_machine_at(r, Some("wayland".into()), Some("".into()));
    assert_eq!(m.cpu_model.as_deref(), Some("Test CPU 9000"));
    assert_eq!(m.cpu_threads, Some(2));
    assert_eq!(m.ram_kb, Some(8_000_000));
    assert_eq!(m.swap_kb, Some(2_000_000));
    assert_eq!(m.kernel.as_deref(), Some("7.0.0-56-generic"));
    assert_eq!(m.os.as_deref(), Some("Ubuntu 26.04.1 LTS"));
    assert_eq!(
        m.gpus,
        vec![
            Gpu {
                vendor_id: Some("0x8086".into()),
                device_id: Some("0x9b41".into()),
                driver: Some("i915".into()),
                driver_version: None,
            },
            Gpu {
                vendor_id: Some("0x10de".into()),
                device_id: Some("0x1d13".into()),
                driver: Some("nvidia".into()),
                driver_version: Some("580.196.07".into()),
            },
        ],
        "card0-eDP-1 is a connector, not a device; only nvidia has a module version"
    );
    assert_eq!(m.session_type.as_deref(), Some("wayland"));
    assert_eq!(m.desktop, None);
}

#[test]
fn test_machine_facts_of_an_empty_root_are_all_unknown() {
    let t = Tmp::new("empty");
    assert_eq!(gather_machine_at(&t.0, None, None), Machine::default());
}
