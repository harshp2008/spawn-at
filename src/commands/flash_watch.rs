//! `spawn-at flash-watch`: the opt-in flash watch and the opt-in sending of its records. It
//! needs no compositor.
//!
//! The files are in `crate::flash_watch` and `crate::flash_send`; the formats in
//! `spawn_at_core::flash_watch` and `spawn_at_core::flash_send`. This module prints the two
//! notices, turns the watch and the sending on and off, deletes the data, shows the records and
//! what will be sent, and asks for deletion of what was sent (`forget`).

use crate::cli::args::{FlashSendCommands, FlashWatchArgs, FlashWatchCommands};
use crate::flash_send::{forget, send_pending, Answer, SendReport, Transport};
use crate::flash_watch::FlashWatchDir;
use spawn_at_core::flash_send::{should_start, Endpoint, MAX_PER_RUN};
use spawn_at_core::flash_watch::{summarize, utc_string, Record, NOTICE_VERSION};
use std::fmt::Write as _;

/// What the user agrees to, printed by `flash-watch on` and above the install question. A change
/// to what is recorded must change this text and raise `NOTICE_VERSION` in spawn-at-core, so an
/// earlier yes no longer counts.
pub const NOTICE: &str = "\
The flash watch checks, on this computer, whether a window that spawn-at
places changes after it is shown (a \"flash\"). It is off unless you turn
it on, and it works only with the GNOME extension (GNOME 45 to 50).

Each time spawn-at places a window, it records on this computer only:
  - the time, the program's file name (for example google-chrome), the
    spawn-at version, and the size and corner you asked for;
  - what the check found: a flash or not, how much of the window changed
    and when, or why it could not tell;
  - how long the window took to appear, how often GNOME Shell drew the
    screen during the check, and the scale of the window's monitor;
  - the computer at that moment: load, CPU and memory pressure, free
    memory and free swap, and how much memory GNOME Shell used;
  - the computer itself: CPU model and count, RAM, swap, graphics chips
    and their drivers (with the nvidia driver version), kernel, system
    name, GNOME version, session type.

It never records: screenshots, what is in a window, window titles, the
command's arguments or paths, your name or your files. The check looks at
small copies of the window's pictures in GNOME Shell's memory and drops
them as soon as it has compared them. It watches each window for 1 to
1.5 seconds; in our test that cost GNOME Shell about 0.07 s of CPU time
per window.

The records stay in ~/.local/state/spawn-at/flash-watch/ until you delete
them. They are sent nowhere unless you also turn on sending, which is a
separate choice: spawn-at flash-watch send on
  Turn it off:          spawn-at flash-watch off
  Delete the records:   spawn-at flash-watch delete
";

/// What the user agrees to by turning sending on (`flash-watch send on`, the second install
/// question). Every field of `spawn_at_core::flash_send::Upload` is named here; a change to what
/// is sent must change this text and raise `NOTICE_VERSION`.
pub const SEND_NOTICE: &str = "\
Sending is a second choice, off unless you turn it on. With it on, each
new flash watch record is also sent to the spawn-at developers, so we can
see where windows still flash and why. It goes to a Google Firebase
(Firestore) database that only the developers can read.

Each record sent holds:
  - a random record id, and a random install id made for this computer;
    it lets you ask for deletion and is not linked to your name;
  - the hour of the spawn (not the minute), the spawn-at version, and the
    program's file name only if it is a common one such as firefox (any
    other program is sent as \"other\");
  - what the check found, the size and corner you asked for, and how
    long the check took in GNOME Shell;
  - how long the window took to appear, how often GNOME Shell drew the
    screen during the check, and the scale of the window's monitor;
  - the computer at that moment: load, CPU and memory pressure, free
    memory and free swap, and how much memory GNOME Shell used;
  - the computer itself: CPU model and count, RAM, swap, graphics chip
    numbers and drivers (with the nvidia driver version), kernel, system
    name, GNOME version, session type;
  - the kind of any error (for example capture-reveal), not its text.

It never sends: screenshots, what is in a window, window titles, app ids,
paths, arguments, your user name or the computer's name. Google receives
your IP address with each request, as with any web request; the records
do not hold it.

Records made before you turn sending on are not sent. Without a network,
up to 200 wait on this computer and go later; a spawn never waits for it.
  See what will be sent:   spawn-at flash-watch send show
  Turn sending off:        spawn-at flash-watch send off
  Delete what was sent:    spawn-at flash-watch forget
";

/// Said when this build has nowhere to send to.
pub const NO_ENDPOINT: &str = "This build of spawn-at has no address to send records to yet, so \
nothing can be sent. Your records stay on this computer.";

fn no_dir() -> String {
    "cannot find the state directory: set HOME or XDG_STATE_HOME".to_string()
}

/// Where and how to send: the endpoint (from `crate::flash_send::endpoint`) and the transport.
pub struct SendEnv<'a> {
    pub endpoint: Result<Option<Endpoint>, String>,
    pub post: Transport<'a>,
}

impl SendEnv<'_> {
    fn require(&self) -> Result<&Endpoint, String> {
        match &self.endpoint {
            Ok(Some(ep)) => Ok(ep),
            Ok(None) => Err(NO_ENDPOINT.to_string()),
            Err(e) => Err(format!("cannot send: {e}")),
        }
    }
}

/// A short name for where the records go.
fn target(ep: &Endpoint) -> String {
    if ep.emulator {
        format!(
            "the Firestore emulator at {} (project {}, test only)",
            ep.base_url, ep.project_id
        )
    } else {
        format!("Firebase project {}", ep.project_id)
    }
}

/// Runs one subcommand against `dir` and returns the text for stdout. `now_ms` is the current
/// Unix time, used to join finished watches before `status`, `list` and `summary`.
pub fn run_with(
    dir: &FlashWatchDir,
    args: FlashWatchArgs,
    now_ms: u64,
    env: &SendEnv,
) -> Result<String, String> {
    let mut out = String::new();
    let io = |e: std::io::Error| format!("{}: {e}", dir.root.display());
    match args.action.unwrap_or(FlashWatchCommands::Status) {
        FlashWatchCommands::On => {
            out.push_str(NOTICE);
            let c = dir.turn_on().map_err(io)?;
            let _ = writeln!(
                out,
                "\nThe flash watch is on (notice version {}, since {} UTC).",
                c.notice_version,
                utc_string(c.since_unix_ms)
            );
            if c.send {
                out.push_str("Sending stays on: spawn-at flash-watch send status\n");
            }
        }
        FlashWatchCommands::Off { delete } => {
            dir.turn_off().map_err(io)?;
            out.push_str("The flash watch is off, and so is sending.");
            if delete {
                dir.delete_data().map_err(io)?;
                out.push_str(" Everything it recorded is deleted.\n");
            } else {
                let n = dir.records().len();
                let _ = writeln!(
                    out,
                    " {n} records are kept; delete them with: spawn-at flash-watch delete"
                );
            }
        }
        FlashWatchCommands::Delete => {
            let n = dir.records().len();
            dir.delete_data().map_err(io)?;
            let _ = writeln!(
                out,
                "Deleted {n} records, every waiting result and every record not sent yet."
            );
            if dir.existing_install_id().is_some() {
                out.push_str(
                    "Records already sent stay with the developers until you run: \
                     spawn-at flash-watch forget\n",
                );
            }
        }
        FlashWatchCommands::Status => {
            let collected = dir.collect(now_ms, &crate::flash_watch::gather_machine);
            for w in &collected.warnings {
                crate::diagnostics::render_warning(w);
            }
            let consent = dir.consent();
            match &consent {
                Some(c) if c.is_on() => {
                    let _ = writeln!(
                        out,
                        "The flash watch is on (since {} UTC).",
                        utc_string(c.since_unix_ms)
                    );
                }
                Some(c) if c.enabled => {
                    let _ = writeln!(
                        out,
                        "The flash watch is off: you agreed to notice version {}, this \
                         version records more (notice {NOTICE_VERSION}). Run \
                         'spawn-at flash-watch on' to read it and agree again.",
                        c.notice_version
                    );
                }
                _ => out.push_str(
                    "The flash watch is off (the default). Turn it on with: spawn-at flash-watch on\n",
                ),
            }
            let recs = dir.records();
            let (all, _) = summarize(&recs);
            let _ = writeln!(
                out,
                "Records: {} ({} flash, {} clean, {} could not be judged, {} without a result).",
                all.total(),
                all.flash,
                all.clean,
                all.cannot_judge,
                all.no_result
            );
            let _ = writeln!(out, "Folder: {}", dir.root.display());
            if consent.is_some_and(|c| c.is_sending()) {
                let _ = writeln!(
                    out,
                    "Sending: on, {} records waiting. Details: spawn-at flash-watch send status",
                    dir.outbox_files().len()
                );
            } else {
                out.push_str(
                    "Sending: off, nothing is sent from this computer. 'spawn-at flash-watch on' \
                     prints what is recorded.\n",
                );
            }
        }
        FlashWatchCommands::List { json, last } => {
            dir.collect(now_ms, &crate::flash_watch::gather_machine);
            let recs = dir.records();
            let skip = if last == 0 {
                0
            } else {
                recs.len().saturating_sub(last)
            };
            for r in &recs[skip..] {
                if json {
                    out.push_str(&serde_json::to_string(r).map_err(|e| e.to_string())?);
                    out.push('\n');
                } else {
                    out.push_str(&list_line(r));
                }
            }
            if recs.is_empty() && !json {
                out.push_str("No records.\n");
            }
        }
        FlashWatchCommands::Summary => {
            dir.collect(now_ms, &crate::flash_watch::gather_machine);
            let recs = dir.records();
            let (all, per) = summarize(&recs);
            let _ = writeln!(
                out,
                "{:<24} {:>6} {:>6} {:>6} {:>8} {:>9}",
                "program", "flash", "clean", "judged", "unknown", "no result"
            );
            for (app, c) in per.iter().chain(std::iter::once(&("all".to_string(), all))) {
                let _ = writeln!(
                    out,
                    "{:<24} {:>6} {:>6} {:>6} {:>8} {:>9}",
                    app,
                    c.flash,
                    c.clean,
                    c.judged(),
                    c.cannot_judge,
                    c.no_result
                );
            }
            out.push_str(
                "flash and clean are counted only where the check could judge the window; \
                 'unknown' could not be judged (see 'spawn-at flash-watch list').\n",
            );
        }
        FlashWatchCommands::Send { action } => run_send(
            dir,
            action.unwrap_or(FlashSendCommands::Status),
            now_ms,
            env,
            &mut out,
        )?,
        FlashWatchCommands::Forget => {
            let ep = env.require()?;
            match forget(dir, ep, now_ms, env.post)? {
                None => out.push_str(
                    "Nothing was ever sent from this computer (it has no install id), so there \
                     is nothing to delete.\n",
                ),
                Some(iid) => {
                    let _ = writeln!(
                        out,
                        "Asked the spawn-at developers to delete every record sent with install \
                         id {iid}. Records not sent yet were dropped. If sending stays on, new \
                         records get a new install id."
                    );
                }
            }
        }
    }
    Ok(out)
}

fn run_send(
    dir: &FlashWatchDir,
    action: FlashSendCommands,
    now_ms: u64,
    env: &SendEnv,
    out: &mut String,
) -> Result<(), String> {
    match action {
        FlashSendCommands::On => {
            let ep = env.require()?;
            out.push_str(SEND_NOTICE);
            dir.set_send(true)?;
            let iid = dir.install_id().map_err(|e| e.to_string())?;
            let _ = writeln!(
                out,
                "\nSending is on. New records go to {}. Your install id is {iid}.",
                target(ep)
            );
        }
        FlashSendCommands::Off => {
            dir.set_send(false)?;
            out.push_str(
                "Sending is off. Records not sent yet were dropped; the records on this computer \
                 stay.\n",
            );
            if dir.existing_install_id().is_some() {
                out.push_str(
                    "Records already sent stay with the developers until you run: spawn-at \
                     flash-watch forget\n",
                );
            }
        }
        FlashSendCommands::Status => {
            let on = dir.consent().is_some_and(|c| c.is_sending());
            let s = dir.sender_state();
            if on {
                out.push_str("Sending is on.\n");
            } else {
                out.push_str(
                    "Sending is off (the default). Turn it on with: spawn-at flash-watch send on\n",
                );
            }
            match &env.endpoint {
                Ok(Some(ep)) => {
                    let _ = writeln!(out, "Records go to: {}", target(ep));
                }
                Ok(None) => {
                    let _ = writeln!(out, "{NO_ENDPOINT}");
                }
                Err(e) => {
                    let _ = writeln!(out, "Cannot send: {e}");
                }
            }
            let _ = writeln!(
                out,
                "Waiting: {}. Sent so far: {}. Refused by the server: {}.",
                dir.outbox_files().len(),
                s.sent_total,
                s.rejected_total
            );
            if let Some(t) = s.last_ok_unix_ms {
                let _ = writeln!(out, "Last reached the server: {} UTC", utc_string(t));
            }
            if let Some(e) = &s.last_error {
                let _ = writeln!(out, "Last problem: {e}");
            }
            if s.next_attempt_unix_ms > now_ms {
                let _ = writeln!(
                    out,
                    "Next try after {} UTC ({} failed tries in a row).",
                    utc_string(s.next_attempt_unix_ms),
                    s.failures
                );
            }
            match dir.existing_install_id() {
                Some(iid) => {
                    let _ = writeln!(out, "Install id: {iid}");
                }
                None => out.push_str("Install id: none (nothing sent yet)\n"),
            }
        }
        FlashSendCommands::Show => {
            dir.collect(now_ms, &crate::flash_watch::gather_machine);
            let files = dir.outbox_files();
            if files.is_empty() {
                out.push_str("No records wait to be sent.\n");
            } else {
                let _ = writeln!(
                    out,
                    "{} records wait. Each is sent as one document, exactly as below:",
                    files.len()
                );
                for f in files {
                    let text = std::fs::read_to_string(&f).map_err(|e| e.to_string())?;
                    out.push_str(text.trim_end());
                    out.push('\n');
                }
            }
        }
        FlashSendCommands::Now { background } => {
            if background {
                // Started by a spawn: quiet, and only when the backoff is over.
                let waiting = dir.outbox_files().len();
                if !should_start(waiting, &dir.sender_state(), now_ms) {
                    return Ok(());
                }
                if let Ok(Some(ep)) = &env.endpoint {
                    let _ = send_pending(dir, ep, now_ms, MAX_PER_RUN, env.post);
                }
                return Ok(());
            }
            let ep = env.require()?;
            if !dir.consent().is_some_and(|c| c.is_sending()) {
                return Err(
                    "sending is off: turn it on with 'spawn-at flash-watch send on'".to_string(),
                );
            }
            dir.collect(now_ms, &crate::flash_watch::gather_machine);
            let rep =
                send_pending(dir, ep, now_ms, MAX_PER_RUN, env.post).map_err(|e| e.to_string())?;
            out.push_str(&report_text(&rep));
        }
    }
    Ok(())
}

/// One run's result in plain words.
fn report_text(r: &SendReport) -> String {
    if r.locked {
        return "Another spawn-at is sending right now; nothing was done.\n".to_string();
    }
    let mut s = format!(
        "Sent {} records ({} had already arrived). Refused by the server: {}. Still waiting: {}.\n",
        r.sent + r.already_there,
        r.already_there,
        r.rejected,
        r.waiting
    );
    if let Some(why) = &r.retry_reason {
        let _ = writeln!(s, "Stopped early ({why}); the rest will be tried later.");
    }
    s
}

/// One record in one line: time, program, verdict, the largest change, the cause and its label.
fn list_line(r: &Record) -> String {
    let change = match &r.worst {
        Some(w) if w.size_changed => format!(" size changed at {:.0} ms", w.t_ms),
        Some(w) => format!(
            " {:.1}% of the window ({}) at {:.0} ms",
            w.share * 100.0,
            w.size_class.as_deref().unwrap_or("?"),
            w.t_ms
        ),
        None => String::new(),
    };
    let reason = r
        .reason
        .as_deref()
        .map(|x| format!(" ({x})"))
        .unwrap_or_default();
    let label = if r.cause.guess { "GUESS" } else { "known" };
    format!(
        "{} UTC  {:<20} {}{reason}{change}\n    {label}: {}\n",
        utc_string(r.unix_ms),
        r.app,
        r.verdict,
        r.cause.text
    )
}

/// The real transport: `curl`.
fn real_post(url: &str, body: &str) -> Answer {
    crate::flash_send::curl_post(url, body)
}

/// [`run_with`] on the user's own folder, printing to stdout.
pub fn run_flash_watch(args: FlashWatchArgs) -> Result<(), String> {
    let dir = FlashWatchDir::from_env().ok_or_else(no_dir)?;
    let env = SendEnv {
        endpoint: crate::flash_send::endpoint(),
        post: &real_post,
    };
    print!(
        "{}",
        run_with(&dir, args, crate::flash_watch::now_ms(), &env)?
    );
    Ok(())
}

/// The install questions, asked by `spawn-at install` in a terminal on a backend with the GNOME
/// extension. Asked only when no choice is stored yet (or a yes was given to an older notice), so
/// a reinstall or an update never asks again and never changes an earlier answer. The default is
/// no, and a no is stored too. After a yes, a build that has somewhere to send to also asks about
/// sending (default no). Errors are printed as warnings.
pub fn ask_at_install(dir: Option<FlashWatchDir>) {
    let Some(dir) = dir else { return };
    if !dir.should_ask() {
        return;
    }
    crate::ui::section("Flash watch (optional)");
    println!("{NOTICE}");
    let yes = dialoguer::Confirm::new()
        .with_prompt(crate::prompts::PROMPT_FLASH_WATCH)
        .default(false)
        .interact()
        .unwrap_or(false);
    if yes {
        match dir.turn_on() {
            Ok(_) => {
                println!("The flash watch is on. Turn it off any time: spawn-at flash-watch off")
            }
            Err(e) => {
                crate::diagnostics::render_warning(&format!(
                    "Could not turn the flash watch on: {e}"
                ));
                return;
            }
        }
        if let Ok(Some(_)) = crate::flash_send::endpoint() {
            println!("\n{SEND_NOTICE}");
            let send = dialoguer::Confirm::new()
                .with_prompt(crate::prompts::PROMPT_FLASH_SEND)
                .default(false)
                .interact()
                .unwrap_or(false);
            if send {
                match dir.set_send(true) {
                    Ok(_) => println!(
                        "Sending is on. Turn it off any time: spawn-at flash-watch send off"
                    ),
                    Err(e) => crate::diagnostics::render_warning(&format!(
                        "Could not turn sending on: {e}"
                    )),
                }
            } else {
                println!("Sending stays off. Turn it on later with: spawn-at flash-watch send on");
            }
        }
    } else {
        // Store the "no", so the question is not asked at the next install either.
        let off = spawn_at_core::flash_watch::Consent {
            enabled: false,
            notice_version: NOTICE_VERSION,
            since_unix_ms: crate::flash_watch::now_ms(),
            ..Default::default()
        };
        if let Err(e) = dir.store_consent(&off) {
            crate::diagnostics::render_warning(&format!("Could not save the answer: {e}"));
        }
        println!("The flash watch stays off. Turn it on later with: spawn-at flash-watch on");
    }
}

#[cfg(test)]
mod tests;
