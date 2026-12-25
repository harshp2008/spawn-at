//! The files of the opt-in flash watch, and the computer facts it records.
//!
//! Everything lives in one folder, `$XDG_STATE_HOME/spawn-at/flash-watch/` (by default
//! `~/.local/state/spawn-at/flash-watch/`), mode 0700, every file 0600:
//!
//! | Path | Written by | What it holds |
//! | :-- | :-- | :-- |
//! | `consent.json` | `flash-watch on` / `off`, `install` | the user's choice ([`Consent`]); absent means off |
//! | `pending/<key>.json` | `spawn` | the spawn's context ([`SpawnContext`]) |
//! | `results/<key>.json` | the GNOME extension | what the watch saw (numbers only) |
//! | `records.jsonl` | [`FlashWatchDir::collect`] | one [`Record`] per watched spawn |
//!
//! Nothing here sends anything anywhere. The pure parts (formats, parsing, the cause guess) are
//! in `spawn_at_core::flash_watch`.

use spawn_at_core::flash_watch::{
    merge, parse_cpuinfo, parse_meminfo, parse_os_release, Consent, Gpu, Machine, Record,
    SpawnContext, WatchResult, MAX_RECORDS, NOTICE_VERSION, PENDING_GRACE_MS,
};
use std::ffi::OsString;
use std::fs;
use std::io::Write;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};

/// The flash watch's folder. Tests point it at a temporary folder; [`FlashWatchDir::from_env`]
/// is the real one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlashWatchDir {
    pub root: PathBuf,
}

/// What [`FlashWatchDir::collect`] did.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Collected {
    /// Records written with the extension's result.
    pub with_result: usize,
    /// Records written as `no_result` (no result after [`PENDING_GRACE_MS`]).
    pub without_result: usize,
    /// Result files with no pending spawn, older than the grace time, deleted unread.
    pub orphans_removed: usize,
    /// Files that could not be read or parsed, deleted (named in the warnings).
    pub unreadable: usize,
    /// New records put in the outbox to be sent (sending on only).
    pub queued: usize,
    pub warnings: Vec<String>,
}

/// The `XDG_STATE_HOME` rule of `needs_logout.rs`: an absolute `$XDG_STATE_HOME`, else
/// `$HOME/.local/state`; `None` when neither gives a path.
pub fn root_from(xdg_state: Option<OsString>, home: Option<OsString>) -> Option<PathBuf> {
    let base = match xdg_state.map(PathBuf::from) {
        Some(p) if p.is_absolute() => p,
        _ => PathBuf::from(home.filter(|h| !h.is_empty())?).join(".local/state"),
    };
    Some(base.join("spawn-at").join("flash-watch"))
}

/// The Unix time now, in milliseconds.
pub fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

/// The version a record names: the release tag of a release build (`build.rs` sets
/// `SPAWN_AT_VERSION`), else `DEV BUILD <crate version> <commit>` so a test build's records are
/// never mistaken for a release's.
pub fn spawn_at_version() -> String {
    match option_env!("SPAWN_AT_VERSION") {
        Some(v) => v.to_string(),
        None => format!(
            "DEV BUILD {} {}",
            env!("CARGO_PKG_VERSION"),
            option_env!("SPAWN_AT_COMMIT_ID").unwrap_or("unknown")
        ),
    }
}

/// A new watch key, `fw-<pid>-<ms>`: a plain file name the extension's validator accepts
/// (`KEY_RE` in flash_watch.js).
pub fn new_key() -> String {
    format!("fw-{}-{}", std::process::id(), now_ms())
}

/// The command's file name only: `/opt/google/chrome/chrome --x` gives `chrome`. Never the path
/// or the arguments, which may name the user's files.
pub fn app_name(command: &[String]) -> String {
    command
        .first()
        .and_then(|c| Path::new(c).file_name())
        .map(|n| n.to_string_lossy().into_owned())
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| "unknown".to_string())
}

pub(crate) fn write_private(path: &Path, text: &str) -> std::io::Result<()> {
    let tmp = path.with_extension("tmp");
    {
        let mut f = fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(&tmp)?;
        f.write_all(text.as_bytes())?;
    }
    fs::rename(&tmp, path)
}

pub(crate) fn ensure_dir(path: &Path) -> std::io::Result<()> {
    fs::create_dir_all(path)?;
    fs::set_permissions(path, fs::Permissions::from_mode(0o700))
}

impl FlashWatchDir {
    /// The real folder, from `$XDG_STATE_HOME` and `$HOME`.
    pub fn from_env() -> Option<Self> {
        root_from(std::env::var_os("XDG_STATE_HOME"), std::env::var_os("HOME"))
            .map(|root| Self { root })
    }

    pub fn consent_path(&self) -> PathBuf {
        self.root.join("consent.json")
    }
    pub fn pending_dir(&self) -> PathBuf {
        self.root.join("pending")
    }
    pub fn results_dir(&self) -> PathBuf {
        self.root.join("results")
    }
    pub fn records_path(&self) -> PathBuf {
        self.root.join("records.jsonl")
    }
    /// Uploads waiting to be sent, one file per record (`crate::flash_send`).
    pub fn outbox_dir(&self) -> PathBuf {
        self.root.join("outbox")
    }
    /// The sender's state between runs ([`spawn_at_core::flash_send::SenderState`]).
    pub fn sender_state_path(&self) -> PathBuf {
        self.root.join("sender.json")
    }
    /// The random install id, made at the first upload.
    pub fn install_id_path(&self) -> PathBuf {
        self.root.join("install_id")
    }
    /// Held by a running sender, so two never send the same upload at once.
    pub fn send_lock_path(&self) -> PathBuf {
        self.root.join("send.lock")
    }

    /// The stored consent; `None` when there is none or it cannot be read.
    pub fn consent(&self) -> Option<Consent> {
        let text = fs::read_to_string(self.consent_path()).ok()?;
        serde_json::from_str(&text).ok()
    }

    /// True when the watch runs: a consent for the current notice.
    pub fn is_on(&self) -> bool {
        self.consent().is_some_and(|c| c.is_on())
    }

    /// Writes `c` as the stored choice (0600).
    pub fn store_consent(&self, c: &Consent) -> std::io::Result<()> {
        ensure_dir(&self.root)?;
        write_private(
            &self.consent_path(),
            &serde_json::to_string(c).map_err(std::io::Error::other)?,
        )
    }

    /// Turns the watch on: stores a yes for [`NOTICE_VERSION`] with the time now. A yes to
    /// sending is kept only when it was given to this same notice; a yes to an older notice
    /// starts with sending off.
    pub fn turn_on(&self) -> std::io::Result<Consent> {
        let old = self.consent().filter(|c| c.is_on());
        let c = Consent {
            enabled: true,
            notice_version: NOTICE_VERSION,
            since_unix_ms: old.as_ref().map_or_else(now_ms, |c| c.since_unix_ms),
            send: old.as_ref().is_some_and(|c| c.send),
            send_since_unix_ms: old.and_then(|c| c.send_since_unix_ms),
        };
        self.store_consent(&c)?;
        Ok(c)
    }

    /// Turns the watch off: stores a no (so `install` does not ask again), with sending off too.
    /// The records stay until [`Self::delete_data`]. Pending spawns and uploads not sent yet are
    /// dropped, so a spawn already running writes no record and nothing more is sent.
    pub fn turn_off(&self) -> std::io::Result<()> {
        self.store_consent(&Consent {
            enabled: false,
            notice_version: NOTICE_VERSION,
            since_unix_ms: now_ms(),
            ..Default::default()
        })?;
        remove_dir_if_there(&self.pending_dir())?;
        remove_dir_if_there(&self.outbox_dir())
    }

    /// Turns sending on or off. On needs the watch on (an error otherwise). Off also drops the
    /// uploads not sent yet; the local records stay.
    pub fn set_send(&self, on: bool) -> Result<Consent, String> {
        let mut c = match self.consent() {
            Some(c) if c.is_on() => c,
            _ if !on => {
                // Nothing to turn off; still make sure nothing waits to be sent.
                remove_dir_if_there(&self.outbox_dir()).map_err(|e| e.to_string())?;
                return Ok(self.consent().unwrap_or_default());
            }
            _ => {
                return Err(
                    "the flash watch is off: turn it on first with 'spawn-at flash-watch on'"
                        .to_string(),
                )
            }
        };
        c.send = on;
        c.send_since_unix_ms = on.then(now_ms);
        self.store_consent(&c).map_err(|e| e.to_string())?;
        if !on {
            remove_dir_if_there(&self.outbox_dir()).map_err(|e| e.to_string())?;
        }
        Ok(c)
    }

    /// True when `install` should ask: no choice stored, or a yes given to an older notice.
    pub fn should_ask(&self) -> bool {
        match self.consent() {
            None => true,
            Some(c) => c.enabled && c.notice_version != NOTICE_VERSION,
        }
    }

    /// Deletes everything recorded (records, pending spawns, results, uploads not sent yet) and
    /// keeps the on/off choices and the install id. What was already sent is deleted with
    /// `flash-watch forget`.
    pub fn delete_data(&self) -> std::io::Result<()> {
        remove_if_there(&self.records_path())?;
        remove_dir_if_there(&self.pending_dir())?;
        remove_dir_if_there(&self.results_dir())?;
        remove_dir_if_there(&self.outbox_dir())
    }

    /// Writes `pending/<key>.json` for a spawn that is being watched.
    pub fn write_pending(&self, ctx: &SpawnContext) -> std::io::Result<()> {
        let dir = self.pending_dir();
        ensure_dir(&self.root)?;
        ensure_dir(&dir)?;
        let text = serde_json::to_string(ctx).map_err(std::io::Error::other)?;
        write_private(&dir.join(format!("{}.json", ctx.key)), &text)
    }

    /// Every record, oldest first. Lines that do not parse are skipped.
    pub fn records(&self) -> Vec<Record> {
        let Ok(text) = fs::read_to_string(self.records_path()) else {
            return Vec::new();
        };
        text.lines()
            .filter_map(|l| serde_json::from_str(l).ok())
            .collect()
    }

    /// Joins each pending spawn with its result into a record. A pending spawn without a result
    /// waits until it is older than [`PENDING_GRACE_MS`], then becomes `no_result`. A result
    /// without a pending spawn is deleted after the same time. `now_ms` is the current Unix
    /// time in milliseconds, and `machine` gives the computer's facts once, when needed.
    pub fn collect(&self, now_ms: u64, machine: &dyn Fn() -> Machine) -> Collected {
        let mut out = Collected::default();
        let mut facts: Option<Machine> = None;
        let mut new_records: Vec<Record> = Vec::new();
        let results = self.results_dir();

        for (path, key) in json_files(&self.pending_dir()) {
            let ctx: SpawnContext = match fs::read_to_string(&path)
                .ok()
                .and_then(|t| serde_json::from_str(&t).ok())
            {
                Some(c) => c,
                None => {
                    out.unreadable += 1;
                    out.warnings
                        .push(format!("unreadable pending file {key}.json, deleted"));
                    let _ = fs::remove_file(&path);
                    continue;
                }
            };
            let result_path = results.join(format!("{key}.json"));
            let result: Option<WatchResult> = match fs::read_to_string(&result_path) {
                Ok(t) => match serde_json::from_str(&t) {
                    Ok(r) => Some(r),
                    Err(e) => {
                        out.unreadable += 1;
                        out.warnings
                            .push(format!("unreadable result {key}.json ({e}), deleted"));
                        let _ = fs::remove_file(&result_path);
                        None
                    }
                },
                Err(_) => None,
            };
            if result.is_none() && now_ms.saturating_sub(ctx.unix_ms) < PENDING_GRACE_MS {
                continue;
            }
            let m = facts.get_or_insert_with(machine);
            if result.is_some() {
                out.with_result += 1;
            } else {
                out.without_result += 1;
            }
            new_records.push(merge(&ctx, result.as_ref(), m));
            let _ = fs::remove_file(&result_path);
            let _ = fs::remove_file(&path);
        }

        // Results whose spawn left no pending file (it was turned off, or the file was lost).
        for (path, _key) in json_files(&results) {
            let old = fs::metadata(&path)
                .and_then(|m| m.modified())
                .ok()
                .and_then(|t| t.elapsed().ok())
                .is_some_and(|age| age.as_millis() as u64 >= PENDING_GRACE_MS);
            if old && fs::remove_file(&path).is_ok() {
                out.orphans_removed += 1;
            }
        }

        if !new_records.is_empty() {
            if let Err(e) = self.append_records(&new_records) {
                out.warnings.push(format!("could not write records: {e}"));
            }
            // Only records made while sending is on are sent; older ones stay local.
            if self.consent().is_some_and(|c| c.is_sending()) {
                match self.queue_uploads(&new_records, now_ms) {
                    Ok(n) => out.queued = n,
                    Err(e) => out
                        .warnings
                        .push(format!("could not queue records for sending: {e}")),
                }
            }
        }
        out
    }

    /// Appends records and keeps the newest [`MAX_RECORDS`].
    fn append_records(&self, new: &[Record]) -> std::io::Result<()> {
        ensure_dir(&self.root)?;
        let mut all = self.records();
        all.extend(new.iter().cloned());
        if all.len() > MAX_RECORDS {
            all.drain(..all.len() - MAX_RECORDS);
        }
        let mut text = String::new();
        for r in &all {
            text.push_str(&serde_json::to_string(r).map_err(std::io::Error::other)?);
            text.push('\n');
        }
        write_private(&self.records_path(), &text)
    }
}

pub(crate) fn remove_if_there(path: &Path) -> std::io::Result<()> {
    match fs::remove_file(path) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

pub(crate) fn remove_dir_if_there(path: &Path) -> std::io::Result<()> {
    match fs::remove_dir_all(path) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

/// `(path, stem)` of every `*.json` file in `dir`, sorted by name; empty when it is missing.
fn json_files(dir: &Path) -> Vec<(PathBuf, String)> {
    let Ok(rd) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut v: Vec<(PathBuf, String)> = rd
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "json"))
        .filter_map(|p| {
            let stem = p.file_stem()?.to_string_lossy().into_owned();
            Some((p, stem))
        })
        .collect();
    v.sort();
    v
}

/// Reads the computer's fixed facts under `root` (`/` for the real computer): CPU model and
/// count, RAM and swap, graphics devices and their drivers, kernel, OS, and the session type and
/// desktop from the environment. Nothing that names the user or their files.
pub fn gather_machine_at(root: &Path, session: Option<String>, desktop: Option<String>) -> Machine {
    let read = |p: &str| fs::read_to_string(root.join(p)).ok();
    let (cpu_model, cpu_threads) = read("proc/cpuinfo")
        .map(|t| parse_cpuinfo(&t))
        .unwrap_or((None, None));
    let mem = read("proc/meminfo").unwrap_or_default();
    let mut gpus = Vec::new();
    if let Ok(rd) = fs::read_dir(root.join("sys/class/drm")) {
        let mut cards: Vec<PathBuf> = rd
            .filter_map(|e| e.ok())
            .map(|e| e.path())
            .filter(|p| {
                p.file_name().is_some_and(|n| {
                    let n = n.to_string_lossy();
                    n.starts_with("card") && n[4..].chars().all(|c| c.is_ascii_digit())
                })
            })
            .collect();
        cards.sort();
        for card in cards {
            let dev = card.join("device");
            let txt = |f: &str| {
                fs::read_to_string(dev.join(f))
                    .ok()
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
            };
            let driver = fs::read_link(dev.join("driver"))
                .ok()
                .and_then(|l| l.file_name().map(|n| n.to_string_lossy().into_owned()));
            // Only out-of-tree drivers such as nvidia have /sys/module/<driver>/version; an
            // in-tree one (i915, amdgpu) goes with the kernel version.
            let driver_version = driver.as_deref().and_then(|d| {
                read(&format!("sys/module/{d}/version"))
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
            });
            gpus.push(Gpu {
                vendor_id: txt("vendor"),
                device_id: txt("device"),
                driver,
                driver_version,
            });
        }
    }
    Machine {
        cpu_model,
        cpu_threads,
        ram_kb: parse_meminfo(&mem, "MemTotal"),
        swap_kb: parse_meminfo(&mem, "SwapTotal"),
        gpus,
        kernel: read("proc/sys/kernel/osrelease").map(|s| s.trim().to_string()),
        os: read("etc/os-release").and_then(|t| parse_os_release(&t)),
        session_type: session.filter(|s| !s.is_empty()),
        desktop: desktop.filter(|s| !s.is_empty()),
    }
}

/// [`gather_machine_at`] for this computer.
pub fn gather_machine() -> Machine {
    gather_machine_at(
        Path::new("/"),
        std::env::var("XDG_SESSION_TYPE").ok(),
        std::env::var("XDG_CURRENT_DESKTOP").ok(),
    )
}

#[cfg(test)]
mod tests;
