use super::*;
use crate::flash_watch::{merge, Machine, SpawnContext, WatchResult};

const RULES: &str = include_str!("../../../../firebase/firestore.rules");
const RESULT_FLASH: &str = include_str!("../../../../tests/fixtures/flash_watch/result_flash.json");

const RID: &str = "0123456789abcdef0123456789abcdef";
const IID: &str = "fedcba9876543210fedcba9876543210";

fn record(app: &str, errors: Vec<String>) -> Record {
    let ctx = SpawnContext {
        key: "fw-4242-1766680000123".to_string(),
        unix_ms: 1_766_683_599_999,
        app: app.to_string(),
        spawn_at_version: "v0.3.0".to_string(),
        backend: "gnome".to_string(),
        requested_size: Some((1100, 760)),
        anchor: Some("top-right".to_string()),
    };
    let r: WatchResult = serde_json::from_str(RESULT_FLASH).expect("fixture parses");
    let machine = Machine {
        cpu_model: Some("Intel(R) Core(TM) i7-10510U CPU @ 1.80GHz".to_string()),
        cpu_threads: Some(8),
        ram_kb: Some(7_405_760),
        kernel: Some("7.0.0-56-generic".to_string()),
        gpus: vec![
            Gpu {
                vendor_id: Some("0x8086".to_string()),
                device_id: Some("0x9b41".to_string()),
                driver: Some("i915".to_string()),
                driver_version: None,
            },
            Gpu {
                vendor_id: Some("0x10de".to_string()),
                device_id: Some("0x1d13".to_string()),
                driver: Some("nvidia".to_string()),
                driver_version: Some("580.196.07".to_string()),
            },
        ],
        ..Default::default()
    };
    let mut rec = merge(&ctx, Some(&r), &machine);
    rec.errors = errors;
    rec
}

/// The object keys of `T`'s JSON form.
fn keys_of(v: &serde_json::Value) -> Vec<String> {
    let mut k: Vec<String> = v.as_object().expect("an object").keys().cloned().collect();
    k.sort();
    k
}

/// The quoted names inside `function <name>() { return [ ... ]; }` of the rules file.
fn rules_list(name: &str) -> Vec<String> {
    let start = RULES
        .find(&format!("function {name}() {{ return ["))
        .unwrap_or_else(|| panic!("rules define {name}"));
    let rest = &RULES[start..];
    let body = &rest[rest.find('[').unwrap() + 1..rest.find(']').unwrap()];
    let mut v: Vec<String> = body
        .split(',')
        .map(|s| s.trim().trim_matches('\'').to_string())
        .filter(|s| !s.is_empty())
        .collect();
    v.sort();
    v
}

/// Every `<path>.size() <= <n>` of the rules, as (the path's last name, n), sorted. `d.app`
/// gives `app`, `m.cpu_model` gives `cpu_model`, `l[0]` gives `l[0]`.
fn rules_limits() -> Vec<(String, usize)> {
    let mut out = Vec::new();
    let parts: Vec<&str> = RULES.split(".size() <= ").collect();
    for w in parts.windows(2) {
        let path = w[0]
            .rsplit(|c: char| c.is_whitespace() || c == '(')
            .next()
            .unwrap();
        let name = path.rsplit('.').next().unwrap().to_string();
        let n: String = w[1].chars().take_while(|c| c.is_ascii_digit()).collect();
        out.push((name, n.parse().unwrap()));
    }
    out.sort();
    out.dedup();
    out
}

#[test]
fn test_the_rules_check_every_field_and_limit() {
    // Catches a field added to the envelope without the rules, which would make the server
    // refuse every upload, and a limit changed on one side only.
    let rec = record("google-chrome", vec![]);
    let up = Upload::from_record(&rec, RID, IID);
    let stored = upload_fields(&up).unwrap();
    let mut top = keys_of(&stored);
    top.push(RECEIVED_FIELD.to_string());
    top.sort();
    assert_eq!(rules_list("uploadKeys"), top);
    let all = keys_of(&serde_json::to_value(&up).unwrap());
    for k in ENVELOPE {
        assert!(all.contains(&k.to_string()), "{k} is an Upload field");
    }
    let del = serde_json::to_value(DeletionRequest {
        upload_schema: UPLOAD_SCHEMA,
        install_id: IID.to_string(),
        hour_unix_ms: 0,
    })
    .unwrap();
    let mut dk = keys_of(&del);
    dk.push(RECEIVED_FIELD.to_string());
    dk.sort();
    assert_eq!(rules_list("deletionKeys"), dk);

    // Each envelope string field and the limit Upload::from_record clips it to, plus the
    // detail. A string field missing here would have no size check in the rules.
    let mut want: Vec<(String, usize)> = [
        ("app", limits::SHORT),
        ("spawn_at_version", limits::VERSION),
        ("backend", limits::SHORT),
        ("reason", limits::SHORT),
        ("window_kind", limits::SHORT),
        ("shell_version", limits::SHORT),
        ("detail", limits::DETAIL),
    ]
    .iter()
    .map(|(k, n)| (k.to_string(), *n))
    .collect();
    want.sort();
    assert_eq!(rules_limits(), want);
    assert_eq!(
        limits::ERROR_KINDS,
        MAX_ERROR_KINDS * limits::ERROR_KIND + MAX_ERROR_KINDS - 1,
        "8 kinds at their longest, joined, fit"
    );
    assert!(RULES.contains(&format!("d.upload_schema == {UPLOAD_SCHEMA}")));
    assert!(RULES.contains(&format!(
        "request.resource.data.upload_schema == {UPLOAD_SCHEMA}"
    )));
    assert!(RULES.contains(&format!("match /{RECORDS_COLLECTION}/")));
    assert!(RULES.contains(&format!("match /{DELETIONS_COLLECTION}/")));
}

#[test]
fn test_an_upload_leaves_out_the_key_the_exact_time_and_error_text() {
    // The watch key holds a process id (fw-4242-...), the time is cut to the hour, and an error
    // text that names a path is sent as its kind only.
    let rec = record(
        "google-chrome",
        vec![
            "capture-reveal:Error opening /home/alice/x".to_string(),
            "capture-reveal:again".to_string(),
            "moment:Permission denied".to_string(),
        ],
    );
    let up = Upload::from_record(&rec, RID, IID);
    let text = serde_json::to_string(&up).unwrap();
    assert!(!text.contains("4242"), "{text}");
    assert!(!text.contains("alice"), "{text}");
    assert!(!text.contains("fw-"), "{text}");
    assert_eq!(up.hour_unix_ms, 1_766_682_000_000);
    assert_eq!(up.error_kinds, "capture-reveal,moment");
    assert_eq!(
        up.machine.gpus,
        vec!["0x8086 0x9b41 i915", "0x10de 0x1d13 nvidia 580.196.07"]
    );
    assert_eq!(up.record_id, RID);
    assert_eq!(up.install_id, IID);
    assert_eq!((up.frame_w, up.frame_h), (Some(120), Some(100)));
    assert_eq!((up.requested_w, up.requested_h), (Some(1100), Some(760)));
    assert_eq!(up.verdict, "flash");
    assert!(up.cause_guess);
}

#[test]
fn test_an_unknown_program_is_sent_as_other() {
    // A private tool's file name never leaves the computer; a listed one is kept.
    assert_eq!(
        Upload::from_record(&record("my-secret-tool", vec![]), RID, IID).app,
        "other"
    );
    assert_eq!(
        Upload::from_record(&record("firefox", vec![]), RID, IID).app,
        "firefox"
    );
    assert_eq!(shared_app_name("Firefox"), "other");
    let mut sorted = KNOWN_APPS.to_vec();
    sorted.sort();
    assert_eq!(sorted, KNOWN_APPS, "KNOWN_APPS stays sorted for review");
}

#[test]
fn test_long_strings_are_clipped_to_the_rules_limits() {
    let mut rec = record("firefox", vec!["x".repeat(500)]);
    rec.machine.cpu_model = Some("C".repeat(300));
    rec.machine.desktop = Some("D".repeat(300));
    rec.spawn_at_version = "V".repeat(300);
    rec.cause.text = "c\u{7}".repeat(300);
    rec.machine.gpus = (0..9)
        .map(|i| Gpu {
            vendor_id: Some(format!("0x{i}")),
            device_id: None,
            driver: Some("d".repeat(90)),
            driver_version: None,
        })
        .collect();
    let up = Upload::from_record(&rec, RID, IID);
    assert_eq!(
        up.machine.cpu_model.unwrap().chars().count(),
        limits::CPU_MODEL
    );
    assert_eq!(up.machine.desktop.unwrap().chars().count(), limits::DESKTOP);
    assert_eq!(up.spawn_at_version.chars().count(), limits::VERSION);
    assert_eq!(up.cause, "c".repeat(300), "control characters dropped");
    assert_eq!(up.machine.gpus.len(), MAX_GPUS);
    assert_eq!(up.machine.gpus[0].chars().count(), limits::GPU);
    assert!(up.machine.gpus[0].starts_with("0x0 ? ddd"));
    assert_eq!(up.error_kinds, "x".repeat(limits::ERROR_KIND));
    // Eight kinds at the longest still fit the rules' limit.
    let errs: Vec<String> = (0..8).map(|i| format!("{i}{}:t", "k".repeat(60))).collect();
    let up = Upload::from_record(&record("firefox", errs), RID, IID);
    assert_eq!(up.error_kinds.chars().count(), limits::ERROR_KINDS);
}

#[test]
fn test_the_largest_upload_fits_the_detail_limit() {
    // Every string of the detail at its limit, made of `"` (2 characters each once in JSON),
    // 4 graphics devices and 8 error kinds: the longest detail this build can make. Catches a
    // new detail field or a longer limit that would push real uploads past the rules' 6000.
    let q = |n: usize| "\"".repeat(n);
    let errs: Vec<String> = (0..8).map(|i| format!("{i}{}:t", q(60))).collect();
    let mut rec = record("firefox", errs);
    rec.anchor = Some(q(500));
    rec.cause.text = q(1000);
    rec.machine.cpu_model = Some(q(500));
    rec.machine.kernel = Some(q(500));
    rec.machine.os = Some(q(500));
    rec.machine.session_type = Some(q(500));
    rec.machine.desktop = Some(q(500));
    rec.machine.gpus = (0..6)
        .map(|_| Gpu {
            vendor_id: Some(q(90)),
            device_id: Some(q(90)),
            driver: Some(q(90)),
            driver_version: Some(q(90)),
        })
        .collect();
    if let Some(w) = rec.worst.as_mut() {
        w.size_class = Some(q(500));
    }
    let up = Upload::from_record(&rec, RID, IID);
    let fields = upload_fields(&up).expect("fits");
    let n = fields[DETAIL_FIELD]["stringValue"]
        .as_str()
        .unwrap()
        .chars()
        .count();
    assert!(n > 2000, "the strings did reach their limits: {n}");
    assert!(n <= 3200, "the largest detail is {n} characters");
    // Over the limit is an error, not a send.
    let mut big = up.clone();
    big.cause = "x".repeat(limits::DETAIL);
    assert!(upload_fields(&big).unwrap_err().contains("more than 6000"));
}

#[test]
fn test_a_gpu_is_one_string_with_a_mark_for_missing_parts() {
    let g = Gpu {
        vendor_id: Some("0x1002".to_string()),
        device_id: None,
        driver: Some("amd gpu".to_string()),
        driver_version: None,
    };
    assert_eq!(gpu_text(&g), "0x1002 ? amd_gpu");
    let nv = Gpu {
        vendor_id: Some("0x10de".to_string()),
        device_id: Some("0x1d13".to_string()),
        driver: Some("nvidia".to_string()),
        driver_version: Some("580.196.07".to_string()),
    };
    assert_eq!(gpu_text(&nv), "0x10de 0x1d13 nvidia 580.196.07");
}

#[test]
fn test_error_kinds_keep_at_most_eight_distinct_kinds() {
    let errs: Vec<String> = (0..12).map(|i| format!("k{i}:text")).collect();
    let k = error_kinds(&errs);
    assert_eq!(k.len(), MAX_ERROR_KINDS);
    assert_eq!(k[0], "k0");
    assert_eq!(error_kinds(&[":only text".to_string()]), vec!["other"]);
    assert_eq!(
        error_kinds(&["Shrink/Failed: x".to_string()]),
        vec!["hrinkailed"]
    );
}

#[test]
fn test_the_endpoint_is_the_compiled_project_or_a_loopback_demo_emulator() {
    // No compiled-in project in this build: no endpoint, so nothing can be sent. Pasting a
    // project id (firebase/README.md, step 6) fails this line on purpose; change it in the same
    // commit, so the step that lets builds send is one reviewed diff.
    assert_eq!(FIREBASE_PROJECT_ID, None);
    assert_eq!(endpoint_from(None, None), Ok(None));
    let ep = endpoint_from(Some("127.0.0.1:8080"), Some("demo-spawn-at-test"))
        .unwrap()
        .unwrap();
    assert_eq!(ep.base_url, "http://127.0.0.1:8080");
    assert_eq!(ep.project_id, "demo-spawn-at-test");
    assert!(ep.emulator);
    assert_eq!(
        endpoint_from(Some("localhost:9"), None)
            .unwrap()
            .unwrap()
            .project_id,
        "demo-spawn-at"
    );
    assert!(endpoint_from(Some("[::1]:8080"), None).unwrap().is_some());
    // Another host, a real project or a project without the emulator are refused, so the
    // environment cannot point the uploads at another server.
    assert!(endpoint_from(Some("example.com:443"), None).is_err());
    assert!(endpoint_from(Some("10.0.0.1:8080"), None).is_err());
    assert!(endpoint_from(Some("127.0.0.1:80x"), None).is_err());
    assert!(endpoint_from(Some("127.0.0.1"), None).is_err());
    assert!(endpoint_from(Some("127.0.0.1:8080"), Some("my-real-project")).is_err());
    assert!(endpoint_from(None, Some("demo-spawn-at")).is_err());
    assert_eq!(endpoint_from(Some("  "), None), Ok(None));
}

#[test]
fn test_ids_and_project_ids_are_checked() {
    assert!(is_hex_id(RID));
    assert!(!is_hex_id(&RID.to_uppercase()));
    assert!(!is_hex_id(&RID[1..]));
    assert_eq!(hex_id(&[0xab; 16]), "ab".repeat(16));
    assert!(is_project_id("spawn-at-flash"));
    assert!(!is_project_id("Spawn-at"));
    assert!(!is_project_id("1spawn"));
    assert!(!is_project_id("short"));
}

#[test]
fn test_firestore_values_have_the_rest_form() {
    let v = serde_json::json!({"s": "x", "i": 3, "u": u64::MAX, "f": 1.5, "w": 1000.0, "b": true,
        "n": null, "l": [1], "m": {"k": "v"}});
    let f = to_firestore_value(&v);
    let m = &f["mapValue"]["fields"];
    assert_eq!(m["s"], serde_json::json!({"stringValue": "x"}));
    assert_eq!(m["i"], serde_json::json!({"integerValue": "3"}));
    assert_eq!(
        m["u"],
        serde_json::json!({"integerValue": i64::MAX.to_string()})
    );
    assert_eq!(m["f"], serde_json::json!({"doubleValue": 1.5}));
    // A float field that happens to be whole stays a double, so the rules' `is number` holds.
    assert_eq!(m["w"], serde_json::json!({"doubleValue": 1000.0}));
    assert_eq!(m["b"], serde_json::json!({"booleanValue": true}));
    assert_eq!(m["n"], serde_json::json!({"nullValue": null}));
    assert_eq!(
        m["l"]["arrayValue"]["values"][0],
        serde_json::json!({"integerValue": "1"})
    );
    assert_eq!(
        m["m"]["mapValue"]["fields"]["k"],
        serde_json::json!({"stringValue": "v"})
    );
}

#[test]
fn test_the_commit_creates_only_and_asks_for_the_server_time() {
    let ep = endpoint_from(Some("127.0.0.1:8080"), None)
        .unwrap()
        .unwrap();
    assert_eq!(
        commit_url(&ep),
        "http://127.0.0.1:8080/v1/projects/demo-spawn-at/databases/(default)/documents:commit"
    );
    let with_key = Endpoint {
        api_key: Some("AIza-test".to_string()),
        ..ep.clone()
    };
    assert!(commit_url(&with_key).ends_with("documents:commit?key=AIza-test"));
    let b = commit_body(
        "demo-spawn-at",
        RECORDS_COLLECTION,
        RID,
        document_fields(&serde_json::json!({"a": 1})),
    );
    let w = &b["writes"][0];
    assert_eq!(
        w["update"]["name"],
        format!("projects/demo-spawn-at/databases/(default)/documents/flash_records/{RID}")
    );
    assert_eq!(w["currentDocument"]["exists"], false);
    assert_eq!(w["updateTransforms"][0]["fieldPath"], RECEIVED_FIELD);
    assert_eq!(w["updateTransforms"][0]["setToServerValue"], "REQUEST_TIME");
    assert_eq!(w["update"]["fields"]["a"]["integerValue"], "1");
}

#[test]
fn test_answers_are_sorted_into_sent_retry_and_rejected() {
    assert_eq!(classify(200, "{}"), Outcome::Sent);
    assert_eq!(classify(409, ""), Outcome::AlreadyThere);
    let pre = r#"{"error":{"code":400,"status":"FAILED_PRECONDITION","message":"no"}}"#;
    assert_eq!(classify(400, pre), Outcome::AlreadyThere);
    let denied = r#"{"error":{"code":403,"status":"PERMISSION_DENIED"}}"#;
    assert_eq!(
        classify(403, denied),
        Outcome::Rejected("HTTP 403 PERMISSION_DENIED".into())
    );
    assert_eq!(classify(400, "{}"), Outcome::Rejected("HTTP 400".into()));
    assert_eq!(classify(0, ""), Outcome::Retry("no answer".into()));
    assert_eq!(classify(404, ""), Outcome::Retry("HTTP 404".into()));
    assert_eq!(classify(429, ""), Outcome::Retry("HTTP 429".into()));
    assert_eq!(classify(503, ""), Outcome::Retry("HTTP 503".into()));
}

#[test]
fn test_backoff_doubles_from_a_minute_to_six_hours() {
    assert_eq!(backoff_ms(0), 0);
    assert_eq!(backoff_ms(1), 60_000);
    assert_eq!(backoff_ms(2), 120_000);
    assert_eq!(backoff_ms(8), 7_680_000);
    assert_eq!(backoff_ms(9), 15_360_000);
    assert_eq!(backoff_ms(10), 21_600_000);
    assert_eq!(backoff_ms(u32::MAX), 21_600_000);
    let s = SenderState {
        next_attempt_unix_ms: 1000,
        ..Default::default()
    };
    assert!(!should_start(0, &s, 5000), "nothing waits");
    assert!(!should_start(3, &s, 999), "backoff not over");
    assert!(should_start(3, &s, 1000));
}

/// `firebase/tests/upload_fields.json`: the Firestore fields of the upload for the flash fixture.
/// firebase/tests/rules_test.mjs posts it (with fresh ids and hour) to the emulator, so the rules
/// are tested with exactly what this build sends. Rewrite it with
/// `SPAWN_AT_WRITE_FIXTURES=1 cargo test -p spawn-at-core flash_send`.
#[test]
fn test_the_rules_fixture_is_what_this_build_sends() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../firebase/tests/upload_fields.json"
    );
    let up = Upload::from_record(&record("google-chrome", vec![]), RID, IID);
    let fields = upload_fields(&up).unwrap();
    let want = format!("{}\n", serde_json::to_string_pretty(&fields).unwrap());
    if std::env::var_os("SPAWN_AT_WRITE_FIXTURES").is_some() {
        std::fs::write(path, &want).unwrap();
    }
    let have = std::fs::read_to_string(path).expect("fixture exists");
    assert_eq!(have, want, "rewrite with SPAWN_AT_WRITE_FIXTURES=1");
}
