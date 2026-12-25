//! # Sending flash watch records: what is sent, where, and how it is encoded
//!
//! Pure: no file, clock, network or environment access. The binary (`src/flash_send.rs`) keeps
//! the outbox, runs `curl` and passes the environment and the time in.
//!
//! Sending is a second yes on top of the flash watch ([`crate::flash_watch::Consent::send`]).
//! Each new [`Record`] becomes one [`Upload`], one Firestore document in the collection
//! [`RECORDS_COLLECTION`]. An [`Upload`] is a strict subset of the record:
//! - no watch key (it holds a process id), no exact time (the hour only);
//! - the program's file name only when it is on [`KNOWN_APPS`], else `other`;
//! - error kinds only (`capture-reveal`), never the error text, which could hold a path;
//! - every string clipped to the limit the Firestore rules check (`firebase/firestore.rules`).
//!
//! The only places a build can send to are the Firestore project compiled in
//! ([`FIREBASE_PROJECT_ID`], `None` until the owner creates it) or a Firestore emulator on this
//! computer's loopback address with a `demo-` project ([`endpoint_from`]).

use crate::flash_watch::{Cost, Gpu, Machine, Moment, Record, StageTiming, Worst};
use serde::{Deserialize, Serialize};

/// The Firestore project of the spawn-at developers. `None` means this build cannot send: the
/// project is created by the owner (firebase/README.md), who then pastes its id here.
pub const FIREBASE_PROJECT_ID: Option<&str> = None;
/// The project's Web API key (Firebase console, Project settings). It is not a secret: it only
/// names the project; the rules in `firebase/firestore.rules` decide what a request may do.
pub const FIREBASE_API_KEY: Option<&str> = None;
/// Firestore's REST address. Only `https` is allowed for it (see `src/flash_send.rs`). Private,
/// so the API pages of the docs site do not print the host: the site check
/// (`crates/xtask/src/docs_html.rs`, `THIRD_PARTY`) refuses any page that names it.
const FIRESTORE_URL: &str = "https://firestore.googleapis.com";

/// The format of an [`Upload`]. The rules accept only this number.
pub const UPLOAD_SCHEMA: u32 = 1;
/// One document per record.
pub const RECORDS_COLLECTION: &str = "flash_records";
/// One document per "delete what I sent" request (`spawn-at flash-watch forget`).
pub const DELETIONS_COLLECTION: &str = "deletion_requests";
/// The field the server fills with its own time (`REQUEST_TIME`); the rules check it.
pub const RECEIVED_FIELD: &str = "received";

/// The [`Upload`] keys stored as Firestore fields of their own: the ones worth filtering on in
/// the console, each checked by the rules. Every other key goes, as compact JSON, into the one
/// string field [`DETAIL_FIELD`]. Firestore rules may evaluate at most 1000 expressions per
/// request, and a check for every field went over it twice in the emulator (flash-firebase-01);
/// with the detail as one string, a new diagnostic number needs no change to the rules.
pub const ENVELOPE: &[&str] = &[
    "upload_schema",
    "record_id",
    "install_id",
    "record_schema",
    "hour_unix_ms",
    "app",
    "spawn_at_version",
    "backend",
    "verdict",
    "reason",
    "window_kind",
    "shell_version",
    "extension_protocol",
    "first_frame_flash",
    "cause_guess",
];
/// The string field holding the rest of the upload.
pub const DETAIL_FIELD: &str = "detail";

/// Most uploads waiting in the outbox; the oldest are dropped first.
pub const MAX_OUTBOX: usize = 200;
/// Most uploads one sender run sends, so a long-offline computer sends in small steps.
pub const MAX_PER_RUN: usize = 20;
/// Most graphics devices sent.
pub const MAX_GPUS: usize = 4;
/// Most error kinds sent.
pub const MAX_ERROR_KINDS: usize = 8;

/// String limits, in characters. `firebase/firestore.rules` checks the same numbers, and
/// `tests::test_the_rules_check_every_field_and_limit` keeps the two in step.
pub mod limits {
    pub const VERSION: usize = 80;
    pub const SHORT: usize = 32;
    pub const CPU_MODEL: usize = 100;
    pub const KERNEL: usize = 64;
    pub const OS: usize = 64;
    pub const DESKTOP: usize = 40;
    pub const CAUSE: usize = 400;
    pub const ERROR_KIND: usize = 40;
    /// The error kinds joined with `,`: 8 kinds of 40 and 7 commas.
    pub const ERROR_KINDS: usize = 327;
    /// One graphics device, `vendor device driver`.
    pub const GPU: usize = 80;
    /// The detail string. The largest possible detail (every string at its limit and made of
    /// `"`, which JSON doubles; 4 devices; 8 error kinds) is 3,124 characters
    /// (`test_the_largest_upload_fits_the_detail_limit`).
    pub const DETAIL: usize = 6000;
    pub const HEX_ID: usize = 32;
}

/// Program file names sent as they are. Any other program is sent as `other`, so a private
/// tool's name never leaves the computer. A list of widely used desktop programs.
pub const KNOWN_APPS: &[&str] = &[
    "alacritty",
    "android-studio",
    "audacity",
    "baobab",
    "blender",
    "brave-browser",
    "chrome",
    "chromium",
    "chromium-browser",
    "code",
    "codium",
    "dbeaver",
    "discord",
    "dolphin",
    "emacs",
    "eog",
    "evince",
    "evolution",
    "firefox",
    "flatpak",
    "foot",
    "geary",
    "gedit",
    "gimp",
    "gnome-calculator",
    "gnome-calendar",
    "gnome-characters",
    "gnome-clocks",
    "gnome-contacts",
    "gnome-control-center",
    "gnome-disks",
    "gnome-maps",
    "gnome-software",
    "gnome-system-monitor",
    "gnome-terminal",
    "gnome-text-editor",
    "gnome-weather",
    "google-chrome",
    "google-chrome-stable",
    "gvim",
    "idea",
    "inkscape",
    "java",
    "kate",
    "kdenlive",
    "keepassxc",
    "kgx",
    "kitty",
    "konsole",
    "krita",
    "libreoffice",
    "loupe",
    "microsoft-edge",
    "mpv",
    "nautilus",
    "obs",
    "obsidian",
    "opera",
    "papers",
    "ptyxis",
    "pycharm",
    "qbittorrent",
    "rhythmbox",
    "shotwell",
    "signal-desktop",
    "simple-scan",
    "slack",
    "snap",
    "soffice",
    "spotify",
    "steam",
    "subl",
    "sublime_text",
    "telegram-desktop",
    "thunderbird",
    "totem",
    "transmission-gtk",
    "vivaldi",
    "vlc",
    "wezterm",
    "wine",
    "xterm",
    "yelp",
    "zed",
    "zoom",
];

/// Where uploads go: Firestore's REST address, the project, and the API key if any.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Endpoint {
    pub base_url: String,
    pub project_id: String,
    pub api_key: Option<String>,
    /// True for a Firestore emulator on this computer (plain `http`, no key).
    pub emulator: bool,
}

/// The endpoint of this build. `emulator` is `SPAWN_AT_FLASH_SEND_EMULATOR` (`host:port`), and
/// `project` is `SPAWN_AT_FLASH_SEND_PROJECT`. An emulator must be on a loopback address
/// (`127.0.0.1`, `localhost`, `[::1]`) and its project must start with `demo-` (the emulator
/// never reaches Google for those), so the environment cannot send records to another server.
/// Without an emulator, the compiled-in project is used; `Ok(None)` when there is none.
pub fn endpoint_from(
    emulator: Option<&str>,
    project: Option<&str>,
) -> Result<Option<Endpoint>, String> {
    let emulator = emulator.map(str::trim).filter(|s| !s.is_empty());
    let project = project.map(str::trim).filter(|s| !s.is_empty());
    match emulator {
        Some(hostport) => {
            let (host, port) = hostport
                .rsplit_once(':')
                .ok_or_else(|| format!("emulator address '{hostport}' is not host:port"))?;
            if !matches!(host, "127.0.0.1" | "localhost" | "[::1]") {
                return Err(format!(
                    "emulator host '{host}' is not a loopback address (127.0.0.1, localhost, [::1])"
                ));
            }
            if port.is_empty() || port.len() > 5 || !port.bytes().all(|b| b.is_ascii_digit()) {
                return Err(format!("emulator port '{port}' is not a number"));
            }
            let p = project.unwrap_or("demo-spawn-at");
            if !p.starts_with("demo-") || !is_project_id(p) {
                return Err(format!(
                    "emulator project '{p}' must be a project id starting with demo-"
                ));
            }
            Ok(Some(Endpoint {
                base_url: format!("http://{host}:{port}"),
                project_id: p.to_string(),
                api_key: None,
                emulator: true,
            }))
        }
        None => {
            if project.is_some() {
                return Err(
                    "SPAWN_AT_FLASH_SEND_PROJECT is only used with SPAWN_AT_FLASH_SEND_EMULATOR"
                        .to_string(),
                );
            }
            Ok(FIREBASE_PROJECT_ID.map(|p| Endpoint {
                base_url: FIRESTORE_URL.to_string(),
                project_id: p.to_string(),
                api_key: FIREBASE_API_KEY.map(str::to_string),
                emulator: false,
            }))
        }
    }
}

/// A Google Cloud project id: 6 to 30 of `a-z`, `0-9`, `-`, starting with a letter.
pub fn is_project_id(s: &str) -> bool {
    (6..=30).contains(&s.len())
        && s.starts_with(|c: char| c.is_ascii_lowercase())
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// A record or install id: exactly 32 lowercase hex digits (128 random bits).
pub fn is_hex_id(s: &str) -> bool {
    s.len() == limits::HEX_ID && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// 32 lowercase hex digits from 16 bytes (the binary reads them from `/dev/urandom`).
pub fn hex_id(bytes: &[u8; 16]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// The program name as sent: itself when it is on [`KNOWN_APPS`], else `other`.
pub fn shared_app_name(app: &str) -> String {
    if KNOWN_APPS.contains(&app) {
        app.to_string()
    } else {
        "other".to_string()
    }
}

/// At most `n` characters, control characters dropped.
pub fn clip(s: &str, n: usize) -> String {
    s.chars().filter(|c| !c.is_control()).take(n).collect()
}

fn clip_opt(s: &Option<String>, n: usize) -> Option<String> {
    s.as_deref().map(|v| clip(v, n))
}

/// The kind of an error, the part before its first `:` (`capture-reveal:Error at /home/x` gives
/// `capture-reveal`), keeping only `a-z`, `0-9`, `-` and `_`. Distinct kinds, at most
/// [`MAX_ERROR_KINDS`], in their first order.
pub fn error_kinds(errors: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for e in errors {
        let head = e.split(':').next().unwrap_or("");
        let kind: String = head
            .chars()
            .filter(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == '-' || *c == '_')
            .take(limits::ERROR_KIND)
            .collect();
        let kind = if kind.is_empty() {
            "other".to_string()
        } else {
            kind
        };
        if !out.contains(&kind) && out.len() < MAX_ERROR_KINDS {
            out.push(kind);
        }
    }
    out
}

/// The Unix time in ms rounded down to the hour.
pub fn to_hour(unix_ms: u64) -> u64 {
    unix_ms - unix_ms % 3_600_000
}

/// One graphics device as sent: `vendor device driver` (`0x8086 0x9b41 i915`), `?` for a part
/// the computer did not give, and the driver's own version after it when it has one
/// (`0x10de 0x1d13 nvidia 580.196.07`). One string, not a map: a map of three checked fields
/// per device went over the rules' 1000-expression limit (flash-firebase-01, B1), and the
/// shape was kept when the devices moved into the detail.
pub fn gpu_text(g: &Gpu) -> String {
    let part = |v: &Option<String>| v.as_deref().unwrap_or("?").replace(' ', "_");
    let mut s = format!(
        "{} {} {}",
        part(&g.vendor_id),
        part(&g.device_id),
        part(&g.driver)
    );
    // A fourth part only when the driver has a version of its own (nvidia).
    if g.driver_version.is_some() {
        s = format!("{s} {}", part(&g.driver_version));
    }
    clip(&s, limits::GPU)
}

/// The computer's facts as sent: strings clipped, at most [`MAX_GPUS`] devices.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct UploadMachine {
    pub cpu_model: Option<String>,
    pub cpu_threads: Option<u32>,
    pub ram_kb: Option<u64>,
    pub swap_kb: Option<u64>,
    pub gpus: Vec<String>,
    pub kernel: Option<String>,
    pub os: Option<String>,
    pub session_type: Option<String>,
    pub desktop: Option<String>,
}

impl UploadMachine {
    pub fn from_machine(m: &Machine) -> Self {
        let s = |v: &Option<String>| clip_opt(v, limits::SHORT);
        Self {
            cpu_model: clip_opt(&m.cpu_model, limits::CPU_MODEL),
            cpu_threads: m.cpu_threads,
            ram_kb: m.ram_kb,
            swap_kb: m.swap_kb,
            gpus: m.gpus.iter().take(MAX_GPUS).map(gpu_text).collect(),
            kernel: clip_opt(&m.kernel, limits::KERNEL),
            os: clip_opt(&m.os, limits::OS),
            session_type: s(&m.session_type),
            desktop: clip_opt(&m.desktop, limits::DESKTOP),
        }
    }
}

/// One Firestore document: what is sent for one record. Every field is listed in the notice
/// (`NOTICE` and `SEND_NOTICE` in `src/commands/flash_watch.rs`) and checked by the rules.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Upload {
    pub upload_schema: u32,
    /// Random, made for this upload only; also the document's id.
    pub record_id: String,
    /// Random, made once per computer and user; lets the user ask for deletion.
    pub install_id: String,
    pub record_schema: u32,
    /// The spawn's time, rounded down to the hour (UTC, Unix ms).
    pub hour_unix_ms: u64,
    pub app: String,
    pub spawn_at_version: String,
    pub backend: String,
    pub verdict: String,
    pub reason: Option<String>,
    pub window_kind: Option<String>,
    pub shell_version: Option<String>,
    pub extension_protocol: Option<u32>,
    pub flash_frames: u32,
    pub first_frame_flash: Option<bool>,
    pub worst: Option<Worst>,
    pub captures: u32,
    pub damage_events: u32,
    pub watch_ms: f64,
    pub frame_w: Option<u32>,
    pub frame_h: Option<u32>,
    pub requested_w: Option<u32>,
    pub requested_h: Option<u32>,
    pub anchor: Option<String>,
    pub moment: Moment,
    pub machine: UploadMachine,
    pub cause: String,
    pub cause_guess: bool,
    pub cost: Cost,
    /// [`error_kinds`] joined with `,` (one string, for the rules' expression limit).
    pub error_kinds: String,
    /// GNOME Shell's stage paints during the watch (frame timing around the reveal).
    pub stage: Option<StageTiming>,
    /// From the start of the spawn command to the reveal, in ms.
    pub hidden_ms: Option<u64>,
    pub monitor_scale: Option<f64>,
}

impl Upload {
    /// The upload for `r`, with the two random ids. See the module text for what is left out.
    pub fn from_record(r: &Record, record_id: &str, install_id: &str) -> Self {
        let s = |v: &Option<String>| clip_opt(v, limits::SHORT);
        let worst = r.worst.as_ref().map(|w| Worst {
            size_class: s(&w.size_class),
            ..w.clone()
        });
        Self {
            upload_schema: UPLOAD_SCHEMA,
            record_id: record_id.to_string(),
            install_id: install_id.to_string(),
            record_schema: r.schema,
            hour_unix_ms: to_hour(r.unix_ms),
            app: shared_app_name(&r.app),
            spawn_at_version: clip(&r.spawn_at_version, limits::VERSION),
            backend: clip(&r.backend, limits::SHORT),
            verdict: clip(&r.verdict, limits::SHORT),
            reason: s(&r.reason),
            window_kind: s(&r.window_kind),
            shell_version: s(&r.shell_version),
            extension_protocol: r.extension_protocol,
            flash_frames: r.flash_frames,
            first_frame_flash: r.first_frame_flash,
            worst,
            captures: r.captures,
            damage_events: r.damage_events,
            watch_ms: r.watch_ms,
            frame_w: r.frame_size.map(|s| s.0),
            frame_h: r.frame_size.map(|s| s.1),
            requested_w: r.requested_size.map(|s| s.0),
            requested_h: r.requested_size.map(|s| s.1),
            anchor: s(&r.anchor),
            moment: r.moment.clone(),
            machine: UploadMachine::from_machine(&r.machine),
            cause: clip(&r.cause.text, limits::CAUSE),
            cause_guess: r.cause.guess,
            cost: r.cost.clone(),
            error_kinds: error_kinds(&r.errors).join(","),
            stage: r.stage.clone(),
            hidden_ms: r.hidden_ms,
            monitor_scale: r.monitor_scale,
        }
    }
}

/// One "delete what this install id sent" request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeletionRequest {
    pub upload_schema: u32,
    pub install_id: String,
    pub hour_unix_ms: u64,
}

/// A JSON value in Firestore's REST form (`{"stringValue": "x"}`, `{"integerValue": "3"}`, ...).
/// Whole numbers become integers and other numbers doubles; a `u64` above `i64::MAX` is clamped.
pub fn to_firestore_value(v: &serde_json::Value) -> serde_json::Value {
    use serde_json::{json, Value};
    match v {
        Value::Null => json!({ "nullValue": null }),
        Value::Bool(b) => json!({ "booleanValue": b }),
        Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                json!({ "integerValue": i.to_string() })
            } else if n.as_u64().is_some() {
                json!({ "integerValue": i64::MAX.to_string() })
            } else {
                json!({ "doubleValue": n.as_f64().unwrap_or(0.0) })
            }
        }
        Value::String(s) => json!({ "stringValue": s }),
        Value::Array(a) => {
            json!({ "arrayValue": { "values": a.iter().map(to_firestore_value).collect::<Vec<_>>() } })
        }
        Value::Object(o) => json!({ "mapValue": { "fields": to_firestore_fields(o) } }),
    }
}

/// The `fields` object of a Firestore document for a JSON object.
pub fn to_firestore_fields(o: &serde_json::Map<String, serde_json::Value>) -> serde_json::Value {
    serde_json::Value::Object(
        o.iter()
            .map(|(k, v)| (k.clone(), to_firestore_value(v)))
            .collect(),
    )
}

/// The Firestore fields of a JSON object (an empty map for anything else).
pub fn document_fields(doc: &serde_json::Value) -> serde_json::Value {
    match doc {
        serde_json::Value::Object(o) => to_firestore_fields(o),
        _ => serde_json::json!({}),
    }
}

/// The upload's fields as stored: the [`ENVELOPE`] keys as Firestore fields of their own, and
/// every other key in one [`DETAIL_FIELD`] string (compact JSON, object keys in order). Errors
/// when the detail is longer than [`limits::DETAIL`] (it cannot be: every string in it is
/// clipped; the check keeps it that way).
pub fn upload_fields(up: &Upload) -> Result<serde_json::Value, String> {
    let v = serde_json::to_value(up).map_err(|e| e.to_string())?;
    let serde_json::Value::Object(mut all) = v else {
        return Err("an upload is not an object".to_string());
    };
    let mut env = serde_json::Map::new();
    for k in ENVELOPE {
        let val = all
            .remove(*k)
            .ok_or_else(|| format!("upload has no field {k}"))?;
        env.insert((*k).to_string(), val);
    }
    let detail =
        serde_json::to_string(&serde_json::Value::Object(all)).map_err(|e| e.to_string())?;
    if detail.chars().count() > limits::DETAIL {
        return Err(format!(
            "upload detail is {} characters, more than {}",
            detail.chars().count(),
            limits::DETAIL
        ));
    }
    env.insert(DETAIL_FIELD.to_string(), serde_json::Value::String(detail));
    Ok(to_firestore_fields(&env))
}

/// The `documents:commit` address of `ep`, with `?key=` when it has an API key.
pub fn commit_url(ep: &Endpoint) -> String {
    let mut url = format!(
        "{}/v1/projects/{}/databases/(default)/documents:commit",
        ep.base_url, ep.project_id
    );
    if let Some(k) = &ep.api_key {
        url.push_str("?key=");
        url.push_str(k);
    }
    url
}

/// The body of a `documents:commit` request that creates `collection/doc_id` with `doc`, only
/// if it does not exist yet, and sets [`RECEIVED_FIELD`] to the server's time. A retry of a
/// document that already arrived fails its precondition instead of writing twice.
pub fn commit_body(
    project_id: &str,
    collection: &str,
    doc_id: &str,
    fields: serde_json::Value,
) -> serde_json::Value {
    serde_json::json!({
        "writes": [{
            "update": {
                "name": format!("projects/{project_id}/databases/(default)/documents/{collection}/{doc_id}"),
                "fields": fields,
            },
            "currentDocument": { "exists": false },
            "updateTransforms": [{ "fieldPath": RECEIVED_FIELD, "setToServerValue": "REQUEST_TIME" }],
        }]
    })
}

/// What one send attempt came to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// Stored.
    Sent,
    /// The document was already there (an earlier attempt arrived but its answer was lost).
    AlreadyThere,
    /// Refused for good (the rules, or a malformed request): dropped, not retried.
    Rejected(String),
    /// Try again later (no network, a timeout, the server busy or not set up yet).
    Retry(String),
}

/// The `status` of a Google API error body (`{"error":{"status":"PERMISSION_DENIED"}}`), or
/// `""`.
fn error_status(body: &str) -> String {
    serde_json::from_str::<serde_json::Value>(body)
        .ok()
        .and_then(|v| {
            let e = v.get("error")?;
            // A JSON error object, or the emulator's list form.
            e.get("status")
                .or_else(|| {
                    e.get(0)
                        .and_then(|x| x.get("error"))
                        .and_then(|x| x.get("status"))
                })
                .and_then(|s| s.as_str())
                .map(str::to_string)
        })
        .unwrap_or_default()
}

/// Sorts an HTTP answer. `status` 0 means curl got no answer (no network, a timeout).
pub fn classify(status: u16, body: &str) -> Outcome {
    let st = error_status(body);
    match status {
        200 => Outcome::Sent,
        0 => Outcome::Retry("no answer".to_string()),
        409 => Outcome::AlreadyThere,
        400 if st == "FAILED_PRECONDITION" || body.contains("already exists") => {
            Outcome::AlreadyThere
        }
        // 404: the project or its database does not exist yet; 401: a bad key. Both are fixed on
        // the server's side, so keep the uploads.
        401 | 404 | 408 | 429 => Outcome::Retry(format!("HTTP {status} {st}").trim().to_string()),
        500..=599 => Outcome::Retry(format!("HTTP {status} {st}").trim().to_string()),
        _ => Outcome::Rejected(format!("HTTP {status} {st}").trim().to_string()),
    }
}

/// The sender's memory between runs (`outbox/state.json`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SenderState {
    /// Failed runs in a row; 0 after a run that reached the server.
    pub failures: u32,
    /// No background run starts before this time (Unix ms).
    pub next_attempt_unix_ms: u64,
    pub last_ok_unix_ms: Option<u64>,
    pub last_error: Option<String>,
    pub sent_total: u64,
    pub rejected_total: u64,
}

/// The wait after `failures` failed runs in a row: 1 min, doubling, at most 6 h.
pub fn backoff_ms(failures: u32) -> u64 {
    if failures == 0 {
        return 0;
    }
    let step = 60_000u64.saturating_mul(1u64 << (failures - 1).min(20));
    step.min(6 * 3_600_000)
}

/// True when a spawn should start the background sender: uploads wait and the backoff is over.
pub fn should_start(waiting: usize, state: &SenderState, now_ms: u64) -> bool {
    waiting > 0 && now_ms >= state.next_attempt_unix_ms
}

#[cfg(test)]
mod tests;
