//! Sending flash watch records, when the user said yes twice (`flash-watch on`, then
//! `flash-watch send on`).
//!
//! The pure parts (what is sent, the Firestore encoding, the endpoint rule, the backoff) are in
//! `spawn_at_core::flash_send`. This module keeps the files, all in the flash watch folder (mode
//! 0700, files 0600):
//!
//! | Path | What it holds |
//! | :-- | :-- |
//! | `outbox/<unix_ms>-<record_id>.json` | one upload waiting to be sent, exactly the JSON that is sent |
//! | `sender.json` | the sender's state ([`SenderState`]): failures in a row, next try, totals |
//! | `install_id` | 32 random hex digits, made at the first upload; `flash-watch forget` replaces it |
//! | `send.lock` | held by a running sender |
//!
//! A spawn never waits for the network: it only checks the outbox and, when uploads wait and
//! the backoff is over, starts `spawn-at flash-watch send now --background` as a separate
//! process and goes on ([`maybe_start_background`]). That process sends at most
//! [`MAX_PER_RUN`](spawn_at_core::flash_send::MAX_PER_RUN) uploads with `curl` (5 s to connect, 15 s per request) and exits.

use crate::flash_watch::{ensure_dir, remove_if_there, write_private, FlashWatchDir};
use spawn_at_core::flash_send::{
    backoff_ms, classify, commit_body, commit_url, document_fields, endpoint_from, hex_id,
    is_hex_id, to_hour, upload_fields, DeletionRequest, Endpoint, Outcome, SenderState, Upload,
    DELETIONS_COLLECTION, MAX_OUTBOX, RECORDS_COLLECTION, UPLOAD_SCHEMA,
};
use spawn_at_core::flash_watch::Record;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

/// `SPAWN_AT_FLASH_SEND_EMULATOR`: `host:port` of a Firestore emulator on this computer.
pub const ENV_EMULATOR: &str = "SPAWN_AT_FLASH_SEND_EMULATOR";
/// `SPAWN_AT_FLASH_SEND_PROJECT`: the emulator's `demo-` project id.
pub const ENV_PROJECT: &str = "SPAWN_AT_FLASH_SEND_PROJECT";

/// This build's endpoint, from the environment and the compiled-in project.
pub fn endpoint() -> Result<Option<Endpoint>, String> {
    endpoint_from(
        std::env::var(ENV_EMULATOR).ok().as_deref(),
        std::env::var(ENV_PROJECT).ok().as_deref(),
    )
}

/// 32 random hex digits from `/dev/urandom`.
pub fn random_id() -> std::io::Result<String> {
    let mut b = [0u8; 16];
    fs::File::open("/dev/urandom")?.read_exact(&mut b)?;
    Ok(hex_id(&b))
}

/// An HTTP answer: `status` 0 when curl got none.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answer {
    pub status: u16,
    pub body: String,
}

/// Posts JSON and returns the answer. Tests pass a fake; [`curl_post`] is the real one.
pub type Transport<'a> = &'a dyn Fn(&str, &str) -> Answer;

/// POSTs `body` to `url` with `curl`: 5 s to connect, 15 s in all, no redirects, `https` only
/// unless the address is a loopback emulator (`http://127.0.0.1`, `http://localhost`,
/// `http://[::1]`). The body goes in on stdin, so it never shows in the process list.
pub fn curl_post(url: &str, body: &str) -> Answer {
    use std::io::Write;
    use std::process::{Command, Stdio};
    let local = ["http://127.0.0.1:", "http://localhost:", "http://[::1]:"]
        .iter()
        .any(|p| url.starts_with(p));
    let proto = if local { "=http" } else { "=https" };
    let child = Command::new("curl")
        .args([
            "-sS",
            "--proto",
            proto,
            "--connect-timeout",
            "5",
            "--max-time",
            "15",
            "-X",
            "POST",
            "-H",
            "Content-Type: application/json",
            "--data-binary",
            "@-",
            "-w",
            "\n%{http_code}",
            url,
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn();
    let Ok(mut child) = child else {
        return Answer {
            status: 0,
            body: "curl could not be started".to_string(),
        };
    };
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(body.as_bytes());
    }
    let Ok(out) = child.wait_with_output() else {
        return Answer {
            status: 0,
            body: String::new(),
        };
    };
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    let (body, code) = text.rsplit_once('\n').unwrap_or(("", text.as_str()));
    Answer {
        status: code.trim().parse().unwrap_or(0),
        body: body.to_string(),
    }
}

/// What one sender run did.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct SendReport {
    pub sent: usize,
    /// Already stored by an earlier attempt whose answer was lost (HTTP 409).
    pub already_there: usize,
    pub rejected: usize,
    /// Uploads still waiting after this run.
    pub waiting: usize,
    /// Why the run stopped early (no network, the server busy), if it did.
    pub retry_reason: Option<String>,
    /// Another sender held the lock; nothing was done.
    pub locked: bool,
}

impl FlashWatchDir {
    /// The install id, made (random) when there is none.
    pub fn install_id(&self) -> std::io::Result<String> {
        if let Some(id) = self.existing_install_id() {
            return Ok(id);
        }
        let id = random_id()?;
        ensure_dir(&self.root)?;
        write_private(&self.install_id_path(), &id)?;
        Ok(id)
    }

    /// The install id if one was made and is well formed.
    pub fn existing_install_id(&self) -> Option<String> {
        let t = fs::read_to_string(self.install_id_path()).ok()?;
        let t = t.trim();
        is_hex_id(t).then(|| t.to_string())
    }

    /// The uploads waiting, oldest first (file names start with their time).
    pub fn outbox_files(&self) -> Vec<PathBuf> {
        let Ok(rd) = fs::read_dir(self.outbox_dir()) else {
            return Vec::new();
        };
        let mut v: Vec<PathBuf> = rd
            .filter_map(|e| e.ok())
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|x| x == "json"))
            .collect();
        v.sort();
        v
    }

    /// Puts one upload per record in the outbox and drops the oldest past [`MAX_OUTBOX`].
    /// Returns how many were queued.
    pub fn queue_uploads(&self, records: &[Record], now_ms: u64) -> std::io::Result<usize> {
        let iid = self.install_id()?;
        let dir = self.outbox_dir();
        ensure_dir(&dir)?;
        for (i, r) in records.iter().enumerate() {
            let rid = random_id()?;
            let up = Upload::from_record(r, &rid, &iid);
            let text = serde_json::to_string_pretty(&up).map_err(std::io::Error::other)?;
            // The time plus the index keeps the order of one batch; the id makes it unique.
            write_private(
                &dir.join(format!("{:013}-{i:03}-{rid}.json", now_ms)),
                &text,
            )?;
        }
        let files = self.outbox_files();
        if files.len() > MAX_OUTBOX {
            for f in &files[..files.len() - MAX_OUTBOX] {
                let _ = fs::remove_file(f);
            }
        }
        Ok(records.len())
    }

    /// The sender's stored state, or the default.
    pub fn sender_state(&self) -> SenderState {
        fs::read_to_string(self.sender_state_path())
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default()
    }

    fn store_sender_state(&self, s: &SenderState) -> std::io::Result<()> {
        ensure_dir(&self.root)?;
        write_private(
            &self.sender_state_path(),
            &serde_json::to_string(s).map_err(std::io::Error::other)?,
        )
    }
}

/// Holds `send.lock` until dropped; `None` when another sender holds it.
fn take_lock(dir: &FlashWatchDir) -> std::io::Result<Option<fs::File>> {
    ensure_dir(&dir.root)?;
    let f = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(dir.send_lock_path())?;
    match f.try_lock() {
        Ok(()) => Ok(Some(f)),
        Err(fs::TryLockError::WouldBlock) => Ok(None),
        Err(fs::TryLockError::Error(e)) => Err(e),
    }
}

/// Sends up to `max` waiting uploads to `ep`, oldest first. Sent and already-there uploads are
/// deleted; a refused one is deleted and counted; the first "try again later" answer stops the
/// run and sets the backoff. Nothing is sent unless sending is on.
pub fn send_pending(
    dir: &FlashWatchDir,
    ep: &Endpoint,
    now_ms: u64,
    max: usize,
    post: Transport,
) -> std::io::Result<SendReport> {
    let mut rep = SendReport::default();
    if !dir.consent().is_some_and(|c| c.is_sending()) {
        rep.waiting = dir.outbox_files().len();
        return Ok(rep);
    }
    let Some(_lock) = take_lock(dir)? else {
        rep.locked = true;
        rep.waiting = dir.outbox_files().len();
        return Ok(rep);
    };
    let mut state = dir.sender_state();
    let url = commit_url(ep);
    let mut reached = false;
    for path in dir.outbox_files().into_iter().take(max) {
        let up: Option<Upload> = fs::read_to_string(&path)
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok());
        let Some(up) = up else {
            // A file this build cannot read is never sent.
            let _ = fs::remove_file(&path);
            rep.rejected += 1;
            state.rejected_total += 1;
            state.last_error = Some("an outbox file could not be read; deleted".to_string());
            continue;
        };
        let fields = match upload_fields(&up) {
            Ok(f) => f,
            Err(why) => {
                // Cannot happen with clipped strings; never send what the rules would refuse.
                let _ = fs::remove_file(&path);
                rep.rejected += 1;
                state.rejected_total += 1;
                state.last_error = Some(format!("not sent: {why}"));
                continue;
            }
        };
        let body = commit_body(&ep.project_id, RECORDS_COLLECTION, &up.record_id, fields);
        let ans = post(&url, &body.to_string());
        match classify(ans.status, &ans.body) {
            Outcome::Sent => {
                reached = true;
                rep.sent += 1;
                state.sent_total += 1;
                let _ = fs::remove_file(&path);
            }
            Outcome::AlreadyThere => {
                reached = true;
                rep.already_there += 1;
                state.sent_total += 1;
                let _ = fs::remove_file(&path);
            }
            Outcome::Rejected(why) => {
                reached = true;
                rep.rejected += 1;
                state.rejected_total += 1;
                state.last_error = Some(format!("refused: {why}"));
                let _ = fs::remove_file(&path);
            }
            Outcome::Retry(why) => {
                rep.retry_reason = Some(why);
                break;
            }
        }
    }
    match &rep.retry_reason {
        Some(why) => {
            state.failures = state.failures.saturating_add(1);
            state.next_attempt_unix_ms = now_ms.saturating_add(backoff_ms(state.failures));
            state.last_error = Some(why.clone());
        }
        None => {
            state.failures = 0;
            state.next_attempt_unix_ms = 0;
            if reached {
                state.last_ok_unix_ms = Some(now_ms);
            }
        }
    }
    dir.store_sender_state(&state)?;
    rep.waiting = dir.outbox_files().len();
    Ok(rep)
}

/// Asks the server to delete everything sent with this computer's install id, then makes a new
/// install id and drops the uploads not sent yet. Returns the old id. When nothing was ever sent
/// from here (no install id), says so and sends nothing.
pub fn forget(
    dir: &FlashWatchDir,
    ep: &Endpoint,
    now_ms: u64,
    post: Transport,
) -> Result<Option<String>, String> {
    let Some(iid) = dir.existing_install_id() else {
        return Ok(None);
    };
    let req = DeletionRequest {
        upload_schema: UPLOAD_SCHEMA,
        install_id: iid.clone(),
        hour_unix_ms: to_hour(now_ms),
    };
    let doc = serde_json::to_value(&req).map_err(|e| e.to_string())?;
    let body = commit_body(
        &ep.project_id,
        DELETIONS_COLLECTION,
        &iid,
        document_fields(&doc),
    );
    let ans = post(&commit_url(ep), &body.to_string());
    match classify(ans.status, &ans.body) {
        Outcome::Sent | Outcome::AlreadyThere => {}
        Outcome::Rejected(why) | Outcome::Retry(why) => {
            return Err(format!(
                "the deletion request did not arrive ({why}); nothing was changed, try again \
                 later. Your install id is {iid}"
            ))
        }
    }
    let _ = crate::flash_watch::remove_dir_if_there(&dir.outbox_dir());
    remove_if_there(&dir.install_id_path()).map_err(|e| e.to_string())?;
    Ok(Some(iid))
}

/// Called by `spawn` after it joined the finished watches: when sending is on, uploads wait and
/// the backoff is over, starts `<this program> flash-watch send now --background` on its own
/// (new process group, no terminal, output dropped) and returns at once. Returns true when it
/// started one. Errors are ignored: a spawn must never fail or wait because of sending.
pub fn maybe_start_background(dir: &FlashWatchDir, now_ms: u64) -> bool {
    match std::env::current_exe() {
        Ok(exe) => maybe_start_background_with(dir, now_ms, &exe),
        Err(_) => false,
    }
}

/// [`maybe_start_background`] with the program to start (tests pass `/bin/true`).
pub fn maybe_start_background_with(dir: &FlashWatchDir, now_ms: u64, exe: &Path) -> bool {
    if !dir.consent().is_some_and(|c| c.is_sending()) {
        return false;
    }
    let waiting = dir.outbox_files().len();
    if !spawn_at_core::flash_send::should_start(waiting, &dir.sender_state(), now_ms) {
        return false;
    }
    start_detached(exe)
}

fn start_detached(exe: &Path) -> bool {
    use std::os::unix::process::CommandExt;
    use std::process::{Command, Stdio};
    Command::new(exe)
        .args(["flash-watch", "send", "now", "--background"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn()
        .is_ok()
}

#[cfg(test)]
mod tests;
