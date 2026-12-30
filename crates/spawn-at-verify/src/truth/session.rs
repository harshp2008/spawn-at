//! The runner: for every run of a plan it asks the phone to record, launches the command under
//! test while the phone films, and copies the clip into the session folder.
//!
//! Session folder layout (`<out>/`):
//! - `plan.toml`: the plan as run;
//! - `runs.jsonl`: one [`RunRecord`] per run;
//! - `<run_id>/phone.mp4`, `<run_id>/launch.stdout`, `<run_id>/launch.stderr`.
//!
//! Phone protocol for [`PhoneMode::App`] (the Android app in `android/flash-truth/`):
//! `adb shell am start -n dev.harshp.flashtruth/.MainActivity -a dev.harshp.flashtruth.RECORD
//! --es run_id <id> --el duration_ms <ms>`; the app writes `recording <unix_ms>` and later
//! `done <bytes>` (or `error <text>`) into `runs/<id>.status` in its external files folder, and
//! the clip as `runs/<id>.mp4` next to it.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

/// The Android app's package.
pub const APP_PACKAGE: &str = "dev.harshp.flashtruth";
/// Where the app keeps its runs on the phone.
pub const APP_RUNS_DIR: &str = "/sdcard/Android/data/dev.harshp.flashtruth/files/runs";
/// Where Samsung's camera app saves videos.
pub const SAMSUNG_CAMERA_DIR: &str = "/sdcard/DCIM/Camera";

/// Who records the clip.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum PhoneMode {
    /// The flash truth app records (plan A).
    #[default]
    App,
    /// Samsung's own camera, already in Slow motion, started and stopped with the volume key
    /// (plan B).
    Samsung,
    /// No phone: only launch and log (dry runs, screen-recording stand-ins).
    None,
}

/// One app of a plan.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AppPlan {
    /// Short name, used in run ids: letters, digits, `-` and `_` only.
    pub name: String,
    /// The command that opens the window, for example a `spawn-at spawn ...` line.
    pub launch: Vec<String>,
    /// Optional command run after each clip, for example one that closes the window.
    #[serde(default)]
    pub after: Vec<String>,
}

/// A plan: which apps, how many times, and the timing.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Plan {
    /// Runs per app.
    #[serde(default = "default_reps")]
    pub reps: u32,
    /// How long the phone films before the launch, so that the clip shows the empty stage.
    #[serde(default = "default_lead_ms")]
    pub lead_ms: u64,
    /// How long the phone films after the launch; the last frames are the settled window.
    #[serde(default = "default_record_ms")]
    pub record_ms: u64,
    /// Pause after each run (after the `after` command), so the screen is quiet again.
    #[serde(default = "default_between_ms")]
    pub between_ms: u64,
    /// Who records.
    #[serde(default)]
    pub phone: PhoneMode,
    /// With `phone = "samsung"`: delete each clip from the phone once its copy on the laptop
    /// has the same SHA-256 (see `delete_checked`). Off by default: the camera folder holds the
    /// owner's own photos and videos too.
    #[serde(default)]
    pub delete_phone_clips: bool,
    /// The apps.
    #[serde(rename = "app")]
    pub apps: Vec<AppPlan>,
}

fn default_reps() -> u32 {
    10
}
fn default_lead_ms() -> u64 {
    800
}
fn default_record_ms() -> u64 {
    3000
}
fn default_between_ms() -> u64 {
    1500
}

impl Plan {
    /// Parses and checks a plan file.
    pub fn from_toml(text: &str) -> Result<Plan, String> {
        let plan: Plan = toml::from_str(text).map_err(|e| format!("plan: {e}"))?;
        if plan.apps.is_empty() {
            return Err("plan: no [[app]]".into());
        }
        for a in &plan.apps {
            if a.name.is_empty()
                || !a
                    .name
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
            {
                return Err(format!(
                    "plan: app name {:?} must be letters, digits, - or _",
                    a.name
                ));
            }
            if a.launch.is_empty() {
                return Err(format!("plan: app {} has an empty launch command", a.name));
            }
        }
        if plan.record_ms < 500 || plan.record_ms > 60_000 {
            return Err("plan: record_ms must be 500 to 60000".into());
        }
        Ok(plan)
    }
}

/// What happened on the phone side of one run.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct PhoneOutcome {
    /// True when a clip was copied into the run folder.
    pub ok: bool,
    /// The clip's path relative to the session folder.
    pub clip: Option<String>,
    /// Laptop time when the phone reported that it was recording.
    pub recording_unix_ms: Option<u64>,
    /// What went wrong.
    pub error: Option<String>,
    /// The clip's path on the phone.
    #[serde(default)]
    pub phone_file: Option<String>,
    /// True when the clip was deleted from the phone after its copy was checked.
    #[serde(default)]
    pub deleted_from_phone: bool,
    /// Why it was not deleted, when the plan asked for it.
    #[serde(default)]
    pub delete_error: Option<String>,
    /// Samsung mode: the camera's own log showed it recording after the start press.
    #[serde(default)]
    pub recording_confirmed: bool,
}

/// One line of `runs.jsonl`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RunRecord {
    /// `<app>-<rep, 3 digits>-<launch unix ms>`.
    pub run_id: String,
    /// The app's name from the plan.
    pub app: String,
    /// 1-based repetition.
    pub rep: u32,
    /// The launch command as run.
    pub launch: Vec<String>,
    /// Laptop wall-clock time just before the launch command started, in ms since 1970.
    pub launch_unix_ms: u64,
    /// How long the launch command ran.
    pub launch_ms: u64,
    /// Its exit code (`None` if it was killed by a signal or could not start).
    pub exit_code: Option<i32>,
    /// Error starting the launch command, if any.
    pub launch_error: Option<String>,
    /// The phone side.
    pub phone: PhoneOutcome,
}

/// Where the runner finds `adb` and which device it talks to.
#[derive(Debug, Clone)]
pub struct Adb {
    /// The `adb` program.
    pub program: PathBuf,
    /// `-s <serial>` when more than one device is attached.
    pub serial: Option<String>,
}

impl Adb {
    fn command(&self) -> Command {
        let mut c = Command::new(&self.program);
        if let Some(s) = &self.serial {
            c.arg("-s").arg(s);
        }
        c
    }

    /// Runs `adb [-s serial] <args>` and returns its standard output, or the error text.
    pub fn run(&self, args: &[&str]) -> Result<String, String> {
        let out = self
            .command()
            .args(args)
            .stdin(Stdio::null())
            .output()
            .map_err(|e| format!("adb {}: {e}", args.join(" ")))?;
        if !out.status.success() {
            return Err(format!(
                "adb {} exited {}: {}",
                args.join(" "),
                out.status,
                String::from_utf8_lossy(&out.stderr).trim()
            ));
        }
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    }

    /// The text of a file on the phone, or `None` if it does not exist yet.
    pub fn cat(&self, path: &str) -> Option<String> {
        self.run(&["shell", &format!("cat {path} 2>/dev/null")])
            .ok()
            .filter(|s| !s.is_empty())
    }
}

/// Milliseconds since 1970 by the laptop's wall clock.
pub fn unix_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// The state the app wrote into `<id>.status`: the last line wins.
#[derive(Debug, Clone, PartialEq)]
pub enum AppStatus {
    /// `recording <unix_ms>` (the phone's clock).
    Recording,
    /// `done <bytes>`.
    Done(u64),
    /// `error <text>`.
    Error(String),
    /// Anything else.
    Unknown(String),
}

/// Reads the last line of a status file.
pub fn parse_status(text: &str) -> AppStatus {
    let line = text
        .lines()
        .rev()
        .find(|l| !l.trim().is_empty())
        .unwrap_or("")
        .trim();
    let (word, rest) = line.split_once(' ').unwrap_or((line, ""));
    match word {
        "recording" => AppStatus::Recording,
        "done" => rest
            .trim()
            .parse()
            .map(AppStatus::Done)
            .unwrap_or(AppStatus::Unknown(line.into())),
        "error" => AppStatus::Error(rest.trim().to_string()),
        _ => AppStatus::Unknown(line.into()),
    }
}

/// Polls `f` every 100 ms until it returns `Some`, for at most `timeout`.
fn poll<T>(timeout: Duration, mut f: impl FnMut() -> Option<T>) -> Option<T> {
    let start = Instant::now();
    loop {
        if let Some(v) = f() {
            return Some(v);
        }
        if start.elapsed() >= timeout {
            return None;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// Starts one recording through the app and waits until the app says it records.
fn app_start(adb: &Adb, run_id: &str, duration_ms: u64) -> Result<u64, String> {
    let component = format!("{APP_PACKAGE}/.MainActivity");
    adb.run(&[
        "shell",
        "am",
        "start",
        "-n",
        &component,
        "-a",
        "dev.harshp.flashtruth.RECORD",
        "--es",
        "run_id",
        run_id,
        "--el",
        "duration_ms",
        &duration_ms.to_string(),
    ])?;
    let status = format!("{APP_RUNS_DIR}/{run_id}.status");
    let got = poll(Duration::from_secs(6), || {
        match adb.cat(&status).map(|t| parse_status(&t)) {
            Some(AppStatus::Recording) | Some(AppStatus::Done(_)) => Some(Ok(unix_ms())),
            Some(AppStatus::Error(e)) => Some(Err(format!("phone: {e}"))),
            _ => None,
        }
    });
    got.unwrap_or_else(|| Err("phone: no `recording` status within 6 s".into()))
}

/// Waits for the app's `done`, then pulls the clip into `run_dir/phone.mp4`.
fn app_collect(adb: &Adb, run_id: &str, run_dir: &Path, wait: Duration) -> Result<(), String> {
    let status = format!("{APP_RUNS_DIR}/{run_id}.status");
    let done = poll(wait, || match adb.cat(&status).map(|t| parse_status(&t)) {
        Some(AppStatus::Done(n)) => Some(Ok(n)),
        Some(AppStatus::Error(e)) => Some(Err(format!("phone: {e}"))),
        _ => None,
    })
    .unwrap_or_else(|| Err(format!("phone: no `done` within {} ms", wait.as_millis())))?;
    if done == 0 {
        return Err("phone: the clip is empty".into());
    }
    let local = run_dir.join("phone.mp4");
    adb.run(&[
        "pull",
        &format!("{APP_RUNS_DIR}/{run_id}.mp4"),
        &local.to_string_lossy(),
    ])?;
    Ok(())
}

/// The newest file in Samsung's camera folder.
fn samsung_newest(adb: &Adb) -> Result<Option<String>, String> {
    let out = adb.run(&["shell", &format!("ls -t {SAMSUNG_CAMERA_DIR}")])?;
    Ok(out
        .lines()
        .map(str::trim)
        .find(|l| l.ends_with(".mp4"))
        .map(str::to_string))
}

/// True for Samsung camera video names: `YYYYMMDD_HHMMSS.mp4`, 8 digits, `_`, 6 digits.
pub fn is_camera_clip_name(name: &str) -> bool {
    let Some(stem) = name.strip_suffix(".mp4") else {
        return false;
    };
    stem.len() == 15
        && stem.bytes().enumerate().all(|(i, b)| {
            if i == 8 {
                b == b'_'
            } else {
                b.is_ascii_digit()
            }
        })
}

/// Deletes the rig's own clip `remote` from the phone, only when all of these hold: its file
/// name is the camera's `YYYYMMDD_HHMMSS.mp4`, the phone says it was last changed no earlier
/// than 2 s before this run started recording (`started_s`, Unix seconds), so it cannot be an
/// older video of the owner's, and the phone's SHA-256 of it equals the SHA-256 of the copy
/// `local` (the laptop's `sha256sum` program). Anything else, or any error, keeps the file.
fn delete_checked(adb: &Adb, remote: &str, local: &Path, started_s: u64) -> Result<(), String> {
    let name = remote.rsplit('/').next().unwrap_or("");
    if !is_camera_clip_name(name) || remote != format!("{SAMSUNG_CAMERA_DIR}/{name}") {
        return Err(format!("not deleted: {name} is not a camera clip name"));
    }
    let mtime: u64 = adb
        .run(&["shell", "stat", "-c", "%Y", remote])?
        .trim()
        .parse()
        .map_err(|_| "not deleted: cannot read its time".to_string())?;
    if started_s == 0 || mtime + 2 < started_s {
        return Err(format!(
            "not deleted: changed at {mtime}, before this run started at {started_s}"
        ));
    }
    let first_word = |s: &str| s.split_whitespace().next().unwrap_or("").to_string();
    let phone = first_word(&adb.run(&["shell", "sha256sum", remote])?);
    let out = Command::new("sha256sum")
        .arg(local)
        .output()
        .map_err(|e| format!("not deleted: sha256sum: {e}"))?;
    let laptop = first_word(&String::from_utf8_lossy(&out.stdout));
    if phone.len() != 64 || phone != laptop {
        return Err(format!(
            "not deleted: phone sha256 {phone:?} differs from the copy's {laptop:?}"
        ));
    }
    adb.run(&["shell", "rm", remote]).map(|_| ())
}

/// The package of Samsung's own camera app.
pub const SAMSUNG_CAMERA_PACKAGE: &str = "com.sec.android.app.camera";

/// Dumps the phone's screen layout to a temporary file in adb's own folder, prints it and
/// removes the file.
const UI_DUMP: &str = "uiautomator dump /data/local/tmp/truth-rig-ui.xml >/dev/null 2>&1; \
     cat /data/local/tmp/truth-rig-ui.xml 2>/dev/null; rm -f /data/local/tmp/truth-rig-ui.xml";

/// True when a screen layout dump shows Samsung's camera idle: its "Start recording" button.
pub fn camera_is_idle(ui_dump: &str) -> bool {
    ui_dump.contains(SAMSUNG_CAMERA_PACKAGE) && ui_dump.contains("content-desc=\"Start recording\"")
}

/// True when the camera's log (`adb logcat -v epoch -s RecordingManager:I`) shows a change to
/// the RECORDING state at or after `since_s` (seconds since 1970).
pub fn log_shows_recording(log: &str, since_s: f64) -> bool {
    log.lines()
        .filter(|l| l.contains("changeRecordingState") && l.trim_end().ends_with("-> RECORDING"))
        .filter_map(|l| l.split_whitespace().next()?.parse::<f64>().ok())
        .any(|t| t >= since_s)
}

/// Waits up to 4 s for the camera's log to show that recording started at or after `since_ms`.
fn confirm_recording(adb: &Adb, since_ms: u64) -> Result<(), String> {
    let since_s = since_ms as f64 / 1000.0;
    // Phone and laptop clocks agree to within a second (both use the network time); read
    // from 2 s before the press.
    let from = format!("{:.3}", since_s - 2.0);
    let deadline = Instant::now() + Duration::from_secs(4);
    loop {
        let log = adb.run(&[
            "logcat",
            "-d",
            "-v",
            "epoch",
            "-t",
            &from,
            "-s",
            "RecordingManager:I",
        ])?;
        if log_shows_recording(&log, since_s - 1.0) {
            return Ok(());
        }
        if Instant::now() >= deadline {
            return Err("phone: the camera did not start recording within 4 s of the press".into());
        }
        std::thread::sleep(Duration::from_millis(300));
    }
}

/// True when `dumpsys window` output says Samsung's camera has the focus.
pub fn camera_has_focus(dumpsys_window: &str) -> bool {
    dumpsys_window
        .lines()
        .filter(|l| l.contains("mCurrentFocus="))
        .any(|l| l.contains(SAMSUNG_CAMERA_PACKAGE))
}

/// Wakes the phone's screen and checks that Samsung's camera is the focused app, before a
/// volume-down press that should start recording. On the launcher, volume-down would only
/// change the volume, and the clip would be lost; a phone left waiting on a tripod dims and its
/// camera app may close itself.
fn samsung_ready(adb: &Adb) -> Result<(), String> {
    adb.run(&["shell", "input", "keyevent", "KEYCODE_WAKEUP"])?;
    std::thread::sleep(Duration::from_millis(300));
    let out = adb.run(&["shell", "dumpsys", "window"])?;
    if camera_has_focus(&out) {
        // In front, but it may already be recording: its voice commands started 3 recordings
        // on their own on 2026-12-31 after hearing "Record Video", and a press then would stop
        // that recording instead of starting ours. The idle viewfinder shows a "Start
        // recording" button; while recording, the dump shows none (or fails).
        let ui = adb.run(&["shell", UI_DUMP])?;
        if camera_is_idle(&ui) {
            return Ok(());
        }
        return Err(
            "phone: Samsung's camera is not idle (already recording, or a menu is open)".into(),
        );
    }
    let focus = out
        .lines()
        .find(|l| l.contains("mCurrentFocus="))
        .unwrap_or("no focused window")
        .trim()
        .to_string();
    Err(format!(
        "phone: Samsung's camera is not in front ({focus}); open it in Slow motion"
    ))
}

fn press_volume_down(adb: &Adb) -> Result<String, String> {
    adb.run(&["shell", "input", "keyevent", "KEYCODE_VOLUME_DOWN"])
}

/// Runs a command with its output in `dir/<stem>.stdout|.stderr`; kills it (by the pid of the
/// child this function started) after `timeout`.
fn run_logged(
    cmd: &[String],
    dir: &Path,
    stem: &str,
    timeout: Duration,
) -> (u64, Option<i32>, Option<String>) {
    let start = Instant::now();
    let files = (
        std::fs::File::create(dir.join(format!("{stem}.stdout"))),
        std::fs::File::create(dir.join(format!("{stem}.stderr"))),
    );
    let (Ok(out), Ok(err)) = files else {
        return (
            0,
            None,
            Some(format!("cannot create {stem} logs in {}", dir.display())),
        );
    };
    let child = Command::new(&cmd[0])
        .args(&cmd[1..])
        .stdin(Stdio::null())
        .stdout(out)
        .stderr(err)
        .spawn();
    let mut child = match child {
        Ok(c) => c,
        Err(e) => return (0, None, Some(format!("{}: {e}", cmd[0]))),
    };
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return (start.elapsed().as_millis() as u64, status.code(), None),
            Ok(None) if start.elapsed() >= timeout => {
                let _ = child.kill();
                let _ = child.wait();
                return (
                    start.elapsed().as_millis() as u64,
                    None,
                    Some(format!("killed after {} ms", timeout.as_millis())),
                );
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(10)),
            Err(e) => {
                return (
                    start.elapsed().as_millis() as u64,
                    None,
                    Some(e.to_string()),
                )
            }
        }
    }
}

/// Runs one run of `app`, rep `rep`: phone start, lead time, launch, film, collect, after.
pub fn run_one(plan: &Plan, app: &AppPlan, rep: u32, adb: &Adb, out: &Path) -> RunRecord {
    let stamp = unix_ms();
    let run_id = format!("{}-{:03}-{}", app.name, rep, stamp);
    let run_dir = out.join(&run_id);
    let mut phone = PhoneOutcome::default();
    if let Err(e) = std::fs::create_dir_all(&run_dir) {
        phone.error = Some(format!("cannot create {}: {e}", run_dir.display()));
    }
    let duration = plan.lead_ms + plan.record_ms;
    let mut samsung_before = None;
    let phone_ready = match plan.phone {
        PhoneMode::None => true,
        PhoneMode::App => match app_start(adb, &run_id, duration) {
            Ok(t) => {
                phone.recording_unix_ms = Some(t);
                true
            }
            Err(e) => {
                phone.error = Some(e);
                false
            }
        },
        PhoneMode::Samsung => {
            let pressed_at = std::cell::Cell::new(0u64);
            match samsung_ready(adb)
                .and_then(|_| samsung_newest(adb))
                .and_then(|b| {
                    pressed_at.set(unix_ms());
                    press_volume_down(adb).map(|_| b)
                })
                .and_then(|b| confirm_recording(adb, pressed_at.get()).map(|_| b))
            {
                Ok(before) => {
                    samsung_before = before;
                    phone.recording_unix_ms = Some(unix_ms());
                    phone.recording_confirmed = true;
                    true
                }
                Err(e) => {
                    phone.error = Some(e);
                    false
                }
            }
        }
    };
    let mut record = RunRecord {
        run_id: run_id.clone(),
        app: app.name.clone(),
        rep,
        launch: app.launch.clone(),
        launch_unix_ms: 0,
        launch_ms: 0,
        exit_code: None,
        launch_error: None,
        phone,
    };
    if !phone_ready {
        record.launch_error = Some("not launched: the phone did not start recording".into());
        return record;
    }
    std::thread::sleep(Duration::from_millis(plan.lead_ms));
    record.launch_unix_ms = unix_ms();
    let (ms, code, err) = run_logged(&app.launch, &run_dir, "launch", Duration::from_secs(30));
    record.launch_ms = ms;
    record.exit_code = code;
    record.launch_error = err;
    // Let the phone film the rest of the clip; the launch time counts against it.
    let filmed = unix_ms().saturating_sub(
        record
            .phone
            .recording_unix_ms
            .unwrap_or(record.launch_unix_ms),
    );
    if filmed < duration {
        std::thread::sleep(Duration::from_millis(duration - filmed));
    }
    match plan.phone {
        PhoneMode::None => {}
        PhoneMode::App => match app_collect(adb, &run_id, &run_dir, Duration::from_secs(15)) {
            Ok(()) => {
                record.phone.ok = true;
                record.phone.clip = Some(format!("{run_id}/phone.mp4"));
            }
            Err(e) => record.phone.error = Some(e),
        },
        PhoneMode::Samsung => {
            let collected = press_volume_down(adb)
                .and_then(|_| {
                    // Samsung's camera writes the slow-motion file after the stop; give it time.
                    poll(Duration::from_secs(10), || match samsung_newest(adb) {
                        Ok(Some(n)) if Some(&n) != samsung_before.as_ref() => Some(Ok(n)),
                        Ok(_) => None,
                        Err(e) => Some(Err(e)),
                    })
                    .unwrap_or_else(|| Err("phone: no new file in DCIM/Camera within 10 s".into()))
                })
                .and_then(|name| {
                    let remote = format!("{SAMSUNG_CAMERA_DIR}/{name}");
                    // The camera may still be writing: wait until the size holds for 0.5 s.
                    let mut last = None;
                    poll(Duration::from_secs(10), || {
                        let size = adb.run(&["shell", "stat", "-c", "%s", &remote]).ok();
                        if size.is_some() && size == last {
                            return Some(());
                        }
                        last = size;
                        std::thread::sleep(Duration::from_millis(400));
                        None
                    });
                    let local = run_dir.join("phone.mp4");
                    adb.run(&["pull", &remote, &local.to_string_lossy()])
                        .map(|_| remote)
                });
            match collected {
                Ok(remote) => {
                    record.phone.ok = true;
                    record.phone.clip = Some(format!("{run_id}/phone.mp4"));
                    record.phone.phone_file = Some(remote.clone());
                    if plan.delete_phone_clips {
                        let started_s = record.phone.recording_unix_ms.unwrap_or(0) / 1000;
                        match delete_checked(adb, &remote, &run_dir.join("phone.mp4"), started_s) {
                            Ok(()) => record.phone.deleted_from_phone = true,
                            Err(e) => record.phone.delete_error = Some(e),
                        }
                    }
                }
                Err(e) => record.phone.error = Some(e),
            }
        }
    }
    if !app.after.is_empty() {
        let (_, code, err) = run_logged(&app.after, &run_dir, "after", Duration::from_secs(30));
        if code != Some(0) {
            let why = err.unwrap_or_else(|| format!("exit {code:?}"));
            let note = format!("after command failed: {why}");
            record.launch_error = Some(match record.launch_error.take() {
                Some(e) => format!("{e}; {note}"),
                None => note,
            });
        }
    }
    std::thread::sleep(Duration::from_millis(plan.between_ms));
    record
}

/// Runs the whole plan: apps in turn (`a1 b1 a2 b2 ...`, so that a slow drift in the machine's
/// state hits every app alike), appending each record to `out/runs.jsonl` as soon as it is done.
pub fn run_plan(
    plan: &Plan,
    plan_text: &str,
    adb: &Adb,
    out: &Path,
) -> Result<Vec<RunRecord>, String> {
    std::fs::create_dir_all(out).map_err(|e| format!("{}: {e}", out.display()))?;
    std::fs::write(out.join("plan.toml"), plan_text).map_err(|e| e.to_string())?;
    let mut log = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(out.join("runs.jsonl"))
        .map_err(|e| e.to_string())?;
    let mut all = Vec::new();
    for rep in 1..=plan.reps {
        for app in &plan.apps {
            let r = run_one(plan, app, rep, adb, out);
            let line = serde_json::to_string(&r).map_err(|e| e.to_string())?;
            writeln!(log, "{line}").map_err(|e| e.to_string())?;
            eprintln!(
                "{}: launch exit {:?}, phone {}",
                r.run_id,
                r.exit_code,
                if r.phone.ok {
                    "ok".to_string()
                } else {
                    r.phone.error.clone().unwrap_or_else(|| "none".into())
                }
            );
            all.push(r);
        }
    }
    Ok(all)
}

/// Asks the app to write `probe.json` (every camera's video capabilities; it opens no camera and
/// changes no setting) and returns its text.
pub fn app_probe(adb: &Adb) -> Result<String, String> {
    let component = format!("{APP_PACKAGE}/.MainActivity");
    let path = APP_RUNS_DIR.trim_end_matches("/runs").to_string() + "/probe.json";
    let before = adb.cat(&path);
    adb.run(&[
        "shell",
        "am",
        "start",
        "-n",
        &component,
        "-a",
        "dev.harshp.flashtruth.PROBE",
    ])?;
    // The app rewrites the file at start and on PROBE; wait up to 5 s for a fresh one.
    poll(Duration::from_secs(5), || {
        adb.cat(&path).filter(|t| before.as_ref() != Some(t))
    })
    .or_else(|| adb.cat(&path))
    .ok_or_else(|| format!("no {path} on the phone; is the app installed and the camera allowed?"))
}

/// Reads `runs.jsonl`.
pub fn read_runs(path: &Path) -> Result<Vec<RunRecord>, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    text.lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| serde_json::from_str(l).map_err(|e| format!("{}: {e}", path.display())))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_camera_must_have_the_focus_before_volume_down() {
        // The launcher line is the one this phone printed at 02:28 on 2026-12-31 with the
        // camera closed; volume-down there would change the volume instead of recording.
        let launcher = "  mCurrentFocus=Window{d370424 u0 com.anthropic.aibo/com.anthropic.claude.aibo.app.AiboLauncherActivity}";
        assert!(!camera_has_focus(launcher));
        let camera = "  mCurrentFocus=Window{1a2b u0 com.sec.android.app.camera/com.sec.android.app.camera.Camera}";
        assert!(camera_has_focus(camera));
        // The package named elsewhere (an earlier focus or a recent task) does not count.
        assert!(!camera_has_focus(
            "  mFocusedApp=com.sec.android.app.camera\n  mCurrentFocus=null"
        ));
    }

    #[test]
    fn the_camera_is_idle_only_with_its_start_button() {
        let idle =
            r#"<node package="com.sec.android.app.camera" content-desc="Start recording" />"#;
        assert!(camera_is_idle(idle));
        // Recording: the button is a stop button; another app in front: not the camera.
        assert!(!camera_is_idle(
            r#"<node package="com.sec.android.app.camera" content-desc="Stop" />"#
        ));
        assert!(!camera_is_idle(
            r#"<node package="com.anthropic.aibo" content-desc="Start recording" />"#
        ));
        assert!(!camera_is_idle(""));
    }

    #[test]
    fn recording_is_confirmed_only_by_a_change_after_the_press() {
        // Lines as `adb logcat -v epoch -s RecordingManager:I` printed them on 2026-12-31.
        let log = "         1798665286.848 17838  9250 I RecordingManager: changeRecordingState : STARTING -> RECORDING\n\
                   1798665356.415 17838  9250 I RecordingManager: changeRecordingState : RECORDING -> STOPPING\n\
                   1798665357.423 17838  9250 I RecordingManager: changeRecordingState : PREPARING -> PREPARED\n";
        assert!(log_shows_recording(log, 1798665286.0));
        // A recording that started before the press does not count, nor does "RECORDING ->".
        assert!(!log_shows_recording(log, 1798665290.0));
    }

    #[test]
    fn only_camera_video_names_may_be_deleted() {
        // The delete step must never match a photo, a screenshot or a renamed file.
        assert!(is_camera_clip_name("20261231_013234.mp4"));
        for bad in [
            "20261231_013234.heic",
            "20261231_013234.mp4.tmp",
            "20261231-013234.mp4",
            "2026123_013234.mp4",
            "20261231_0132345.mp4",
            "my_video.mp4",
            "../20261231_013234.mp4",
            "",
        ] {
            assert!(!is_camera_clip_name(bad), "{bad}");
        }
    }

    #[test]
    fn status_last_line_wins() {
        assert_eq!(parse_status("recording 1\n"), AppStatus::Recording);
        assert_eq!(
            parse_status("recording 1\ndone 12345\n"),
            AppStatus::Done(12345)
        );
        assert_eq!(
            parse_status("recording 1\nerror camera in use"),
            AppStatus::Error("camera in use".into())
        );
        assert!(matches!(parse_status("done x"), AppStatus::Unknown(_)));
    }

    #[test]
    fn plan_defaults_and_checks() {
        let p = Plan::from_toml("[[app]]\nname = \"calc\"\nlaunch = [\"true\"]\n").unwrap();
        assert_eq!(
            (p.reps, p.lead_ms, p.record_ms, p.phone),
            (10, 800, 3000, PhoneMode::App)
        );
        assert!(Plan::from_toml("reps = 1\n").is_err());
        assert!(Plan::from_toml("[[app]]\nname = \"a b\"\nlaunch = [\"true\"]\n").is_err());
        assert!(Plan::from_toml("[[app]]\nname = \"a\"\nlaunch = []\n").is_err());
        assert!(
            Plan::from_toml("record_ms = 100\n[[app]]\nname = \"a\"\nlaunch = [\"true\"]\n")
                .is_err()
        );
        let s =
            Plan::from_toml("phone = \"samsung\"\n[[app]]\nname = \"a\"\nlaunch = [\"true\"]\n")
                .unwrap();
        assert_eq!(s.phone, PhoneMode::Samsung);
    }
}
