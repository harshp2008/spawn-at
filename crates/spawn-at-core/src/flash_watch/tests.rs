use super::*;

// The two result files are made by the real flash_watch.js with a fake host
// (tests/fixtures/flash_watch/, see tests/flash_watch_contract_test.js), so these tests read the
// format the extension writes.
const RESULT_FLASH: &str = include_str!("../../../../tests/fixtures/flash_watch/result_flash.json");
const RESULT_CLEAN: &str = include_str!("../../../../tests/fixtures/flash_watch/result_clean.json");

fn ctx(key: &str) -> SpawnContext {
    SpawnContext {
        key: key.to_string(),
        unix_ms: 1_766_680_000_000,
        app: "google-chrome".to_string(),
        spawn_at_version: "DEV BUILD".to_string(),
        backend: "gnome".to_string(),
        requested_size: Some((1100, 760)),
        anchor: Some("top-right".to_string()),
    }
}

fn machine(threads: u32) -> Machine {
    Machine {
        cpu_model: Some("Intel(R) Core(TM) i7-10510U CPU @ 1.80GHz".to_string()),
        cpu_threads: Some(threads),
        ram_kb: Some(7_405_760),
        ..Default::default()
    }
}

fn result(text: &str) -> WatchResult {
    serde_json::from_str(text).expect("fixture parses")
}

#[test]
fn test_the_extensions_flash_result_parses_with_every_field() {
    let r = result(RESULT_FLASH);
    assert_eq!(r.schema, RESULT_SCHEMA);
    assert_eq!(r.verdict, "flash");
    assert_eq!(r.window_kind.as_deref(), Some("XWayland"));
    assert_eq!(r.first_frame_flash, Some(true));
    let w = r.worst.as_ref().unwrap();
    assert_eq!(w.size_class.as_deref(), Some("large"));
    assert_eq!(w.share, 1.0);
    assert_eq!(r.frames.len(), 2);
    assert_eq!(r.frame_size, Some((120, 100)));
    assert!(r.moment.is_some());
}

#[test]
fn test_the_extensions_clean_result_parses() {
    let r = result(RESULT_CLEAN);
    assert_eq!(r.verdict, "clean");
    assert_eq!(r.window_kind.as_deref(), Some("NativeWayland"));
    assert!(r.worst.is_none());
}

#[test]
fn test_moment_parses_load_pressure_and_memory() {
    let m = parse_moment(result(RESULT_FLASH).moment.as_ref().unwrap());
    assert_eq!(m.load_1m, Some(2.31));
    assert_eq!(m.load_5m, Some(1.80));
    assert_eq!(m.load_15m, Some(1.20));
    assert_eq!(m.cpu_pressure_10s, Some(4.5));
    assert_eq!(m.memory_pressure_10s, Some(12.4));
    assert_eq!(m.memory_pressure_full_10s, Some(3.1));
    assert_eq!(m.mem_total_kb, Some(7_405_760));
    assert_eq!(m.mem_available_kb, Some(2_927_328));
    assert_eq!(m.swap_total_kb, Some(7_897_176));
    assert_eq!(m.swap_free_kb, Some(2_211_000));
}

#[test]
fn test_moment_without_psi_or_with_garbage_is_none_not_a_panic() {
    let m = parse_moment(&RawMoment {
        loadavg: Some("x y".to_string()),
        pressure_cpu: None,
        pressure_memory: Some("nonsense".to_string()),
        meminfo: Some("MemTotal: lots kB".to_string()),
        shell_status: Some("VmRSS: many kB".to_string()),
    });
    assert_eq!(m, Moment::default());
}

#[test]
fn test_the_new_diagnostics_reach_the_record() {
    // The flash fixture (made by flash_watch.js): the Shell's memory, 4 stage paints with one
    // 98 ms gap, the reveal 1500 ms after the spawn's start, monitor scale 1.25.
    let r = result(RESULT_FLASH);
    let mut c = ctx("fw-4242-1766680000000");
    c.unix_ms = 1_766_680_000_000;
    let rec = merge(&c, Some(&r), &machine(8));
    assert_eq!(rec.schema, 2);
    assert_eq!(rec.moment.shell_rss_kb, Some(412_344));
    assert_eq!(rec.moment.shell_swap_kb, Some(90_112));
    let s = rec.stage.as_ref().unwrap();
    assert_eq!((s.paints, s.slow_gaps, s.max_gap_ms), (4, 1, 98.0));
    assert_eq!(rec.hidden_ms, Some(1500));
    assert_eq!(rec.monitor_scale, Some(1.25));
    // A reveal "before" the spawn (clocks that disagree) gives no hidden time, not a wrap.
    c.unix_ms = 1_766_690_000_000;
    assert_eq!(merge(&c, Some(&r), &machine(8)).hidden_ms, None);
}

#[test]
fn test_a_flash_with_a_long_stage_gap_names_it_in_the_cause() {
    let mut r = result(RESULT_FLASH);
    let m = Moment::default();
    assert!(!guess_cause("flash", Some(&r), &m, Some(8))
        .text
        .contains("drew no frame"));
    r.stage.as_mut().unwrap().max_gap_ms = 240.4;
    let c = guess_cause("flash", Some(&r), &m, Some(8));
    assert!(c.guess);
    assert!(
        c.text
            .ends_with("; GNOME Shell drew no frame for 240 ms during the watch"),
        "{}",
        c.text
    );
    // Only flashes get it: a clean window's cause is known, not a guess about stalls.
    let clean = guess_cause("clean", Some(&r), &m, Some(8));
    assert!(!clean.text.contains("drew no frame"));
}

#[test]
fn test_a_schema_one_record_line_still_parses() {
    // A line written by PR #113's build has none of the new fields.
    let r = result(RESULT_FLASH);
    let mut v = serde_json::to_value(merge(&ctx("k"), Some(&r), &machine(8))).unwrap();
    let o = v.as_object_mut().unwrap();
    for k in ["stage", "hidden_ms", "monitor_scale"] {
        o.remove(k);
    }
    o["moment"].as_object_mut().unwrap().remove("shell_rss_kb");
    o["moment"].as_object_mut().unwrap().remove("shell_swap_kb");
    o.insert("schema".to_string(), serde_json::json!(1));
    let back: Record = serde_json::from_value(v).unwrap();
    assert_eq!(back.schema, 1);
    assert_eq!(back.stage, None);
    assert_eq!(back.moment.shell_rss_kb, None);
}

#[test]
fn test_cpuinfo_model_and_count() {
    let text = "processor\t: 0\nmodel name\t: Intel(R) Core(TM) i7-10510U CPU @ 1.80GHz\n\n\
                processor\t: 1\nmodel name\t: Intel(R) Core(TM) i7-10510U CPU @ 1.80GHz\n";
    let (model, n) = parse_cpuinfo(text);
    assert_eq!(
        model.as_deref(),
        Some("Intel(R) Core(TM) i7-10510U CPU @ 1.80GHz")
    );
    assert_eq!(n, Some(2));
    assert_eq!(parse_cpuinfo(""), (None, None));
}

#[test]
fn test_os_release_pretty_name() {
    assert_eq!(
        parse_os_release("NAME=\"Ubuntu\"\nPRETTY_NAME=\"Ubuntu 26.04.1 LTS\"\n").as_deref(),
        Some("Ubuntu 26.04.1 LTS")
    );
    assert_eq!(parse_os_release("NAME=x\n"), None);
}

#[test]
fn test_merge_joins_context_result_and_machine() {
    let r = result(RESULT_FLASH);
    let rec = merge(&ctx(&r.key), Some(&r), &machine(8));
    assert_eq!(rec.schema, RECORD_SCHEMA);
    assert_eq!(rec.verdict, "flash");
    assert_eq!(rec.app, "google-chrome");
    assert_eq!(rec.extension_protocol, Some(8));
    assert_eq!(rec.requested_size, Some((1100, 760)));
    assert_eq!(rec.moment.load_1m, Some(2.31));
    assert_eq!(
        rec.machine.cpu_model.as_deref(),
        Some("Intel(R) Core(TM) i7-10510U CPU @ 1.80GHz")
    );
    assert!(rec.cause.guess);
    // XWayland, first frame, whole window: the blank-frame guess; memory pressure 12.4% > 10%
    assert!(
        rec.cause.text.starts_with("an X11 app showed an empty"),
        "{}",
        rec.cause.text
    );
    assert!(rec.cause.text.contains("memory pressure 12.4%"));
}

#[test]
fn test_merge_without_a_result_is_no_result_marked_as_a_guess() {
    let rec = merge(&ctx("fw-1"), None, &machine(8));
    assert_eq!(rec.verdict, "no_result");
    assert!(rec.cause.guess);
    assert!(rec.cause.text.contains("protocol 8"));
    assert_eq!(rec.moment, Moment::default());
}

#[test]
fn test_merge_ignores_a_result_of_another_schema_and_says_so() {
    let mut r = result(RESULT_FLASH);
    r.schema = 99;
    let rec = merge(&ctx(&r.key), Some(&r), &machine(8));
    assert_eq!(rec.verdict, "no_result");
    assert_eq!(rec.errors, vec!["result schema 99 is not 1; ignored"]);
}

#[test]
fn test_record_round_trips_through_json() {
    let r = result(RESULT_FLASH);
    let rec = merge(&ctx(&r.key), Some(&r), &machine(8));
    let back: Record = serde_json::from_str(&serde_json::to_string(&rec).unwrap()).unwrap();
    assert_eq!(back, rec);
}

fn flash_with(kind: &str, first: bool, class: &str, size_changed: bool) -> WatchResult {
    let mut r = result(RESULT_FLASH);
    r.window_kind = Some(kind.to_string());
    r.first_frame_flash = Some(first);
    let w = r.worst.as_mut().unwrap();
    w.size_class = Some(class.to_string());
    w.size_changed = size_changed;
    r.moment = None;
    r
}

#[test]
fn test_cause_guesses_for_each_kind_of_flash() {
    let quiet = Moment::default();
    let g = |r: &WatchResult| guess_cause("flash", Some(r), &quiet, Some(8)).text;
    assert_eq!(
        g(&flash_with("NativeWayland", true, "size", true)),
        "the window changed size after it was shown"
    );
    assert!(g(&flash_with("X11", true, "large", false)).starts_with("an X11 app"));
    assert!(g(&flash_with("NativeWayland", true, "large", false))
        .starts_with("the app drew its finished picture only after"));
    assert!(g(&flash_with("NativeWayland", false, "tiny", false))
        .starts_with("a small change after the reveal"));
    assert_eq!(
        g(&flash_with("NativeWayland", true, "patch", false)),
        "part of the window was redrawn after it was shown"
    );
}

#[test]
fn test_cannot_judge_and_clean_causes_are_known_not_guesses() {
    let mut r = result(RESULT_CLEAN);
    let m = Moment::default();
    assert!(!guess_cause("clean", Some(&r), &m, None).guess);
    for (reason, start) in [
        ("still-changing", "the window kept redrawing"),
        ("dark-or-clear", "the window stayed dark"),
        ("closed-during-watch", "the window was closed"),
        ("capture-failed", "the pictures could not be taken"),
        ("no-capture", "the pictures could not be taken"),
    ] {
        r.reason = Some(reason.to_string());
        let c = guess_cause("cannot_judge", Some(&r), &m, None);
        assert!(!c.guess);
        assert!(c.text.starts_with(start), "{reason}: {}", c.text);
    }
}

#[test]
fn test_busy_rule_load_above_cpus_or_memory_pressure_above_10() {
    let m = |load: f64, mem: Option<f64>| Moment {
        load_1m: Some(load),
        memory_pressure_10s: mem,
        ..Default::default()
    };
    assert!(!looked_busy(&m(8.0, Some(10.0)), Some(8)));
    assert!(looked_busy(&m(8.01, None), Some(8)));
    assert!(looked_busy(&m(0.1, Some(10.1)), Some(8)));
    assert!(
        !looked_busy(&m(99.0, None), None),
        "no CPU count: load is not judged"
    );
}

#[test]
fn test_consent_is_on_only_when_enabled_for_this_notice() {
    let c = |enabled, v| Consent {
        enabled,
        notice_version: v,
        since_unix_ms: 0,
        ..Default::default()
    };
    assert!(c(true, NOTICE_VERSION).is_on());
    assert!(!c(false, NOTICE_VERSION).is_on());
    assert!(!c(true, NOTICE_VERSION + 1).is_on());
    assert!(!c(true, 0).is_on());
}

#[test]
fn test_sending_needs_the_watch_on_and_its_own_yes() {
    let c = |enabled, v, send| Consent {
        enabled,
        notice_version: v,
        send,
        ..Default::default()
    };
    assert!(c(true, NOTICE_VERSION, true).is_sending());
    assert!(!c(true, NOTICE_VERSION, false).is_sending());
    assert!(!c(false, NOTICE_VERSION, true).is_sending(), "watch off");
    assert!(
        !c(true, 1, true).is_sending(),
        "a yes to notice 1 sends nothing"
    );
    // A consent file written by PR #113's build (notice 1, no send field) parses, as not sending.
    let old: Consent =
        serde_json::from_str(r#"{"enabled":true,"notice_version":1,"since_unix_ms":5}"#).unwrap();
    assert!(!old.send && !old.is_on() && !old.is_sending());
    assert_eq!(NOTICE_VERSION, 2, "raised for sending (flash-firebase-01)");
}

#[test]
fn test_summary_counts_per_verdict_and_app() {
    let r = result(RESULT_FLASH);
    let mut a = merge(&ctx("a"), Some(&r), &machine(8));
    let b = merge(&ctx("b"), None, &machine(8));
    let mut c = a.clone();
    c.app = "eog".to_string();
    c.verdict = "clean".to_string();
    a.verdict = "flash".to_string();
    let mut d = c.clone();
    d.verdict = "cannot_judge".to_string();
    let (all, per) = summarize(&[a, b, c, d]);
    assert_eq!(
        all,
        Counts {
            flash: 1,
            clean: 1,
            cannot_judge: 1,
            no_result: 1
        }
    );
    assert_eq!(all.judged(), 2);
    assert_eq!(all.total(), 4);
    assert_eq!(per.len(), 2);
    assert_eq!(per[0].0, "eog");
    assert_eq!(per[1].1.no_result, 1);
}

#[test]
fn test_utc_string() {
    assert_eq!(utc_string(0), "1970-01-01 00:00:00");
    assert_eq!(utc_string(951_782_400_000), "2000-02-29 00:00:00");
    assert_eq!(utc_string(1_766_680_000_123), "2025-12-25 16:26:40");
    assert_eq!(utc_string(1_798_243_199_000), "2026-12-25 23:59:59");
}
