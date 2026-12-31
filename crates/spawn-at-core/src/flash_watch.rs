//! # The opt-in flash watch: records, parsing and the cause guess
//!
//! Pure: no file, clock or environment access. The binary (`src/flash_watch.rs`) reads the
//! files and passes their text and the time in.
//!
//! What happens, in order:
//! 1. The user turns the watch on (`spawn-at flash-watch on`, or "yes" at `spawn-at install`).
//!    That writes a [`Consent`].
//! 2. Each `spawn` writes a [`SpawnContext`] (`pending/<key>.json`) and asks the GNOME extension
//!    to watch the window with that key.
//! 3. The extension compares the pictures of the window after its reveal and writes a
//!    [`WatchResult`] (`results/<key>.json`, `assets/gnome/modern/flash_watch.js`).
//! 4. The next `spawn` or `flash-watch` command joins the two with the computer's facts
//!    ([`Machine`], [`Moment`]) into a [`Record`] (one line of `records.jsonl`), see [`merge`].
//!
//! Nothing here sends anything anywhere.

use serde::{Deserialize, Serialize};

/// Version of the text the user agreed to (`flash-watch on`, the install question). Raise it
/// when the list of what is recorded changes: a consent for an older version counts as off.
pub const NOTICE_VERSION: u32 = 1;
/// The extension's result format this build reads (`RESULT_SCHEMA` in flash_watch.js).
pub const RESULT_SCHEMA: u32 = 1;
/// The format of a [`Record`].
pub const RECORD_SCHEMA: u32 = 1;
/// A pending spawn with no result after this long becomes a `no_result` record (ms). The watch
/// itself ends at most 1.5 s after the reveal, and the CLI waits for the window up to about 4 s.
pub const PENDING_GRACE_MS: u64 = 120_000;
/// Most records kept; the oldest are dropped first.
pub const MAX_RECORDS: usize = 1000;

/// The user's yes. Off is the absence of this file, or `enabled: false`, or an older
/// [`NOTICE_VERSION`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Consent {
    pub enabled: bool,
    pub notice_version: u32,
    pub since_unix_ms: u64,
}

impl Consent {
    /// True when the watch should run: enabled, for the current notice.
    pub fn is_on(&self) -> bool {
        self.enabled && self.notice_version == NOTICE_VERSION
    }
}

/// What the CLI knows at the spawn. `app` is the command's file name only (`google-chrome`, not
/// its path or arguments); a window title is never read.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpawnContext {
    pub key: String,
    pub unix_ms: u64,
    pub app: String,
    pub spawn_at_version: String,
    pub backend: String,
    #[serde(default)]
    pub requested_size: Option<(u32, u32)>,
    #[serde(default)]
    pub anchor: Option<String>,
}

/// The largest difference the extension found (fractions of the window, 0 to 1).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Worst {
    pub t_ms: f64,
    pub share: f64,
    pub max_delta: u32,
    pub size_changed: bool,
    pub size_class: Option<String>,
    #[serde(default)]
    pub bbox: Option<BBox>,
}

/// Bounding box of a difference, as fractions of the window (0 to 1). It says where in the
/// window the change was, not what was there.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BBox {
    pub x0: f64,
    pub y0: f64,
    pub x1: f64,
    pub y1: f64,
}

/// One earlier picture against the settled one.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FrameDiff {
    pub t_ms: f64,
    pub share: f64,
    pub size_changed: bool,
    /// The picture is a flash: its size changed or enough of it differs (`minFlashShare`).
    pub differs: bool,
    /// The picture differs, but by less than `minFlashShare`: not a flash. Absent before 2026-12-31.
    #[serde(default)]
    pub minor: bool,
}

/// What the watch cost inside the Shell, in milliseconds.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Cost {
    /// Taking the GPU copies, on the Shell's main thread.
    pub capture_main_ms: f64,
    /// Reading them back and shrinking them, wall time (partly in a worker thread).
    pub shrink_wall_ms: f64,
    /// The per-pixel comparison, on the Shell's main thread.
    pub judge_main_ms: f64,
}

/// The kernel's text at the reveal, as the extension read it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct RawMoment {
    pub loadavg: Option<String>,
    pub pressure_cpu: Option<String>,
    pub pressure_memory: Option<String>,
    pub meminfo: Option<String>,
}

/// The extension's result file (`results/<key>.json`). Unknown fields are ignored.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WatchResult {
    pub schema: u32,
    pub key: String,
    #[serde(default)]
    pub window_kind: Option<String>,
    #[serde(default)]
    pub protocol: Option<u32>,
    #[serde(default)]
    pub shell_version: Option<String>,
    pub verdict: String,
    #[serde(default)]
    pub reason: Option<String>,
    #[serde(default)]
    pub captures: u32,
    #[serde(default)]
    pub flash_frames: u32,
    /// Pictures that differ by less than `minFlashShare` of the window (not flashes).
    #[serde(default)]
    pub minor_frames: u32,
    #[serde(default)]
    pub first_frame_flash: Option<bool>,
    #[serde(default)]
    pub worst: Option<Worst>,
    #[serde(default)]
    pub frames: Vec<FrameDiff>,
    #[serde(default)]
    pub dark_share: Option<f64>,
    #[serde(default)]
    pub quiet: Option<bool>,
    #[serde(default)]
    pub damage_events: u32,
    #[serde(default)]
    pub watch_ms: f64,
    #[serde(default)]
    pub frame_size: Option<(u32, u32)>,
    #[serde(default)]
    pub cost: Cost,
    #[serde(default)]
    pub moment: Option<RawMoment>,
    #[serde(default)]
    pub errors: Vec<String>,
}

/// The computer's state at the reveal, parsed from [`RawMoment`]. `None` where the kernel gave
/// nothing (no `/proc/pressure` without PSI, for example).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Moment {
    pub load_1m: Option<f64>,
    pub load_5m: Option<f64>,
    pub load_15m: Option<f64>,
    /// Share of the last 10 s in which some task waited for a CPU, in percent.
    pub cpu_pressure_10s: Option<f64>,
    /// Share of the last 10 s in which some task waited for memory, in percent.
    pub memory_pressure_10s: Option<f64>,
    /// Same, all tasks at once (the "full" line).
    pub memory_pressure_full_10s: Option<f64>,
    pub mem_total_kb: Option<u64>,
    pub mem_available_kb: Option<u64>,
    pub swap_total_kb: Option<u64>,
    pub swap_free_kb: Option<u64>,
}

/// One graphics device, from `/sys/class/drm/card*/device`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Gpu {
    /// PCI vendor id, for example `0x8086` (Intel), `0x10de` (NVIDIA), `0x1002` (AMD).
    pub vendor_id: Option<String>,
    pub device_id: Option<String>,
    /// The kernel driver, for example `i915`, `amdgpu`, `nvidia`.
    pub driver: Option<String>,
}

/// The computer's fixed facts, read at each record.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Machine {
    pub cpu_model: Option<String>,
    pub cpu_threads: Option<u32>,
    pub ram_kb: Option<u64>,
    pub swap_kb: Option<u64>,
    pub gpus: Vec<Gpu>,
    pub kernel: Option<String>,
    pub os: Option<String>,
    /// `XDG_SESSION_TYPE` of the spawn, for example `wayland`.
    pub session_type: Option<String>,
    /// `XDG_CURRENT_DESKTOP` of the spawn, for example `ubuntu:GNOME`.
    pub desktop: Option<String>,
}

/// The likely cause of what was seen. `guess` is true when it is reasoning from the numbers,
/// not a measured fact.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cause {
    pub text: String,
    pub guess: bool,
}

/// One line of `records.jsonl`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Record {
    pub schema: u32,
    pub key: String,
    pub unix_ms: u64,
    pub app: String,
    pub spawn_at_version: String,
    pub backend: String,
    /// `flash`, `clean`, `cannot_judge` or `no_result`.
    pub verdict: String,
    pub reason: Option<String>,
    pub window_kind: Option<String>,
    pub shell_version: Option<String>,
    pub extension_protocol: Option<u32>,
    pub flash_frames: u32,
    /// Small redraws after the reveal that are not flashes (0 in records made before 2026-12-31).
    #[serde(default)]
    pub minor_frames: u32,
    pub first_frame_flash: Option<bool>,
    pub worst: Option<Worst>,
    pub captures: u32,
    pub damage_events: u32,
    pub watch_ms: f64,
    pub frame_size: Option<(u32, u32)>,
    pub requested_size: Option<(u32, u32)>,
    pub anchor: Option<String>,
    pub moment: Moment,
    pub machine: Machine,
    pub cause: Cause,
    pub cost: Cost,
    pub errors: Vec<String>,
}

fn first_f64(word: Option<&str>) -> Option<f64> {
    word?.parse().ok()
}

/// The `avg10` value of the line starting with `which` (`some` or `full`) of a
/// `/proc/pressure/*` file: `some avg10=1.23 avg60=0.50 avg300=0.10 total=12345`.
pub fn parse_pressure(text: &str, which: &str) -> Option<f64> {
    let line = text
        .lines()
        .find(|l| l.split_whitespace().next() == Some(which))?;
    line.split_whitespace()
        .find_map(|w| w.strip_prefix("avg10="))
        .and_then(|v| v.parse().ok())
}

/// The value in kB of `key` in `/proc/meminfo` text (`MemTotal:  7405760 kB`).
pub fn parse_meminfo(text: &str, key: &str) -> Option<u64> {
    let line = text.lines().find(|l| l.split(':').next() == Some(key))?;
    line.split(':')
        .nth(1)?
        .split_whitespace()
        .next()?
        .parse()
        .ok()
}

/// Parses the kernel text the extension read at the reveal.
pub fn parse_moment(raw: &RawMoment) -> Moment {
    let mut words = raw.loadavg.as_deref().unwrap_or("").split_whitespace();
    let (l1, l5, l15) = (
        first_f64(words.next()),
        first_f64(words.next()),
        first_f64(words.next()),
    );
    let cpu = raw.pressure_cpu.as_deref();
    let mem = raw.pressure_memory.as_deref();
    let mi = raw.meminfo.as_deref().unwrap_or("");
    Moment {
        load_1m: l1,
        load_5m: l5,
        load_15m: l15,
        cpu_pressure_10s: cpu.and_then(|t| parse_pressure(t, "some")),
        memory_pressure_10s: mem.and_then(|t| parse_pressure(t, "some")),
        memory_pressure_full_10s: mem.and_then(|t| parse_pressure(t, "full")),
        mem_total_kb: parse_meminfo(mi, "MemTotal"),
        mem_available_kb: parse_meminfo(mi, "MemAvailable"),
        swap_total_kb: parse_meminfo(mi, "SwapTotal"),
        swap_free_kb: parse_meminfo(mi, "SwapFree"),
    }
}

/// The CPU model (`model name` of the first CPU) and the number of CPUs listed, from
/// `/proc/cpuinfo`.
pub fn parse_cpuinfo(text: &str) -> (Option<String>, Option<u32>) {
    let model = text
        .lines()
        .find(|l| l.starts_with("model name"))
        .and_then(|l| l.split_once(':'))
        .map(|(_, v)| v.trim().to_string())
        .filter(|v| !v.is_empty());
    let n = text.lines().filter(|l| l.starts_with("processor")).count() as u32;
    (model, (n > 0).then_some(n))
}

/// `PRETTY_NAME` of `/etc/os-release`, without quotes.
pub fn parse_os_release(text: &str) -> Option<String> {
    let v = text.lines().find_map(|l| l.strip_prefix("PRETTY_NAME="))?;
    let v = v.trim().trim_matches('"').trim();
    (!v.is_empty()).then(|| v.to_string())
}

/// True when the computer looked busy at the reveal: a 1-minute load above the number of CPUs,
/// or some task waiting for memory more than 10% of the last 10 s. Both thresholds are a
/// judgement, not measured limits.
pub fn looked_busy(m: &Moment, cpu_threads: Option<u32>) -> bool {
    let load_high = match (m.load_1m, cpu_threads) {
        (Some(l), Some(n)) if n > 0 => l > f64::from(n),
        _ => false,
    };
    load_high || m.memory_pressure_10s.is_some_and(|p| p > 10.0)
}

fn busy_note(m: &Moment, cpu_threads: Option<u32>) -> String {
    if !looked_busy(m, cpu_threads) {
        return String::new();
    }
    let mut parts = Vec::new();
    if let (Some(l), Some(n)) = (m.load_1m, cpu_threads) {
        parts.push(format!("load {l:.2} on {n} CPUs"));
    }
    if let Some(p) = m.memory_pressure_10s {
        parts.push(format!("memory pressure {p:.1}%"));
    }
    format!("; the computer was busy ({})", parts.join(", "))
}

/// The likely cause of a record's verdict. For a flash every text is a guess from the numbers
/// (`guess: true`); for "cannot judge" and "no result" it says why, which is known.
pub fn guess_cause(
    verdict: &str,
    result: Option<&WatchResult>,
    moment: &Moment,
    cpu_threads: Option<u32>,
) -> Cause {
    let known = |t: &str| Cause {
        text: t.to_string(),
        guess: false,
    };
    let Some(r) = result else {
        return Cause {
            text:
                "no result from the extension: it may be older than protocol 8 (log out and back \
                   in after an update), the window was not shown through spawn-at, or the watch \
                   was skipped"
                    .to_string(),
            guess: true,
        };
    };
    match verdict {
        "clean" => known(if r.minor_frames > 0 {
            "only small redraws after the reveal (under a quarter of the window, such as a cursor, \
             a caret, a spinner or a list filling in); not counted as a flash"
        } else if r.captures <= 1 {
            "nothing changed: the window did not redraw after it was shown"
        } else {
            "nothing changed: every picture after the reveal matched the settled window"
        }),
        "cannot_judge" => known(match r.reason.as_deref() {
            Some("still-changing") => {
                "the window kept redrawing until the watch ended (an animation or a video)"
            }
            Some("dark-or-clear") => {
                "the window stayed dark or see-through, so a dark app and an empty window look alike"
            }
            Some("closed-during-watch") => "the window was closed during the watch",
            Some("capture-failed") | Some("no-capture") => {
                "the pictures could not be taken (see errors)"
            }
            _ => "the extension could not judge this window",
        }),
        "flash" => {
            let w = r.worst.as_ref();
            let class = w.and_then(|w| w.size_class.as_deref()).unwrap_or("");
            let first = r.first_frame_flash == Some(true);
            let x11 = matches!(r.window_kind.as_deref(), Some("XWayland") | Some("X11"));
            let base = if w.is_some_and(|w| w.size_changed) {
                "the window changed size after it was shown"
            } else if first && x11 && class == "large" {
                "an X11 app showed an empty or unfinished first picture (the XWayland blank frame)"
            } else if first && class == "large" {
                "the app drew its finished picture only after spawn-at showed the window"
            } else if class == "tiny" && !first {
                "a small change after the reveal, such as a cursor, a caret or a spinner"
            } else {
                "part of the window was redrawn after it was shown"
            };
            Cause {
                text: format!("{base}{}", busy_note(moment, cpu_threads)),
                guess: true,
            }
        }
        _ => known("unknown verdict"),
    }
}

/// Joins a spawn's context, the extension's result (if any) and the computer's facts. Without a
/// result the verdict is `no_result`; a result of another schema counts as no result, with an
/// error naming it.
pub fn merge(ctx: &SpawnContext, result: Option<&WatchResult>, machine: &Machine) -> Record {
    let mut errors = Vec::new();
    let result = match result {
        Some(r) if r.schema != RESULT_SCHEMA => {
            errors.push(format!(
                "result schema {} is not {RESULT_SCHEMA}; ignored",
                r.schema
            ));
            None
        }
        other => other,
    };
    let moment = result
        .and_then(|r| r.moment.as_ref())
        .map(parse_moment)
        .unwrap_or_default();
    let verdict = result
        .map_or("no_result", |r| r.verdict.as_str())
        .to_string();
    let cause = guess_cause(&verdict, result, &moment, machine.cpu_threads);
    if let Some(r) = result {
        errors.extend(r.errors.iter().cloned());
    }
    Record {
        schema: RECORD_SCHEMA,
        key: ctx.key.clone(),
        unix_ms: ctx.unix_ms,
        app: ctx.app.clone(),
        spawn_at_version: ctx.spawn_at_version.clone(),
        backend: ctx.backend.clone(),
        reason: result.and_then(|r| r.reason.clone()),
        window_kind: result.and_then(|r| r.window_kind.clone()),
        shell_version: result.and_then(|r| r.shell_version.clone()),
        extension_protocol: result.and_then(|r| r.protocol),
        flash_frames: result.map_or(0, |r| r.flash_frames),
        minor_frames: result.map_or(0, |r| r.minor_frames),
        first_frame_flash: result.and_then(|r| r.first_frame_flash),
        worst: result.and_then(|r| r.worst.clone()),
        captures: result.map_or(0, |r| r.captures),
        damage_events: result.map_or(0, |r| r.damage_events),
        watch_ms: result.map_or(0.0, |r| r.watch_ms),
        frame_size: result.and_then(|r| r.frame_size),
        requested_size: ctx.requested_size,
        anchor: ctx.anchor.clone(),
        cost: result.map(|r| r.cost.clone()).unwrap_or_default(),
        verdict,
        moment,
        machine: machine.clone(),
        cause,
        errors,
    }
}

/// Counts of records by verdict, overall and per app.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Counts {
    pub flash: usize,
    pub clean: usize,
    pub cannot_judge: usize,
    pub no_result: usize,
}

impl Counts {
    fn add(&mut self, verdict: &str) {
        match verdict {
            "flash" => self.flash += 1,
            "clean" => self.clean += 1,
            "cannot_judge" => self.cannot_judge += 1,
            _ => self.no_result += 1,
        }
    }

    /// Spawns that were judged (flash or clean).
    pub fn judged(&self) -> usize {
        self.flash + self.clean
    }

    /// All records.
    pub fn total(&self) -> usize {
        self.judged() + self.cannot_judge + self.no_result
    }
}

/// The counts overall and per app (sorted by app name), for `flash-watch summary`.
pub fn summarize(records: &[Record]) -> (Counts, Vec<(String, Counts)>) {
    let mut all = Counts::default();
    let mut per: std::collections::BTreeMap<String, Counts> = Default::default();
    for r in records {
        all.add(&r.verdict);
        per.entry(r.app.clone()).or_default().add(&r.verdict);
    }
    (all, per.into_iter().collect())
}

/// `YYYY-MM-DD HH:MM:SS` UTC for a Unix time in milliseconds (proleptic Gregorian calendar).
pub fn utc_string(unix_ms: u64) -> String {
    let secs = unix_ms / 1000;
    let (days, rem) = (secs / 86_400, secs % 86_400);
    // Howard Hinnant's civil_from_days, for days since 1970-01-01.
    let z = days as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!(
        "{y:04}-{m:02}-{d:02} {:02}:{:02}:{:02}",
        rem / 3600,
        (rem % 3600) / 60,
        rem % 60
    )
}

#[cfg(test)]
mod tests;
