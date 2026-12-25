//! `spawn-at flash-watch`: the opt-in local flash watch. It needs no compositor.
//!
//! The files are in `crate::flash_watch` and the formats in `spawn_at_core::flash_watch`. This
//! module prints the notice, turns the watch on and off, deletes the data and shows the records.
//! Nothing here, or anywhere in spawn-at, sends a record off the computer.

use crate::cli::args::{FlashWatchArgs, FlashWatchCommands};
use crate::flash_watch::FlashWatchDir;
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
  - the computer at that moment: load, CPU and memory pressure, free
    memory and free swap;
  - the computer itself: CPU model and count, RAM, swap, graphics chips
    and their drivers, kernel, system name, GNOME version, session type.

It never records: screenshots, what is in a window, window titles, the
command's arguments or paths, your name or your files. The check looks at
small copies of the window's pictures in GNOME Shell's memory and drops
them as soon as it has compared them. It watches each window for 1 to
1.5 seconds; in our test that cost GNOME Shell about 0.07 s of CPU time
per window.

Nothing is sent anywhere. The records stay in
~/.local/state/spawn-at/flash-watch/ until you delete them.
  Turn it off:          spawn-at flash-watch off
  Delete the records:   spawn-at flash-watch delete
";

fn no_dir() -> String {
    "cannot find the state directory: set HOME or XDG_STATE_HOME".to_string()
}

/// Runs one subcommand against `dir` and returns the text for stdout. `now_ms` is the current
/// Unix time, used to join finished watches before `status`, `list` and `summary`.
pub fn run_with(dir: &FlashWatchDir, args: FlashWatchArgs, now_ms: u64) -> Result<String, String> {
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
        }
        FlashWatchCommands::Off { delete } => {
            dir.turn_off().map_err(io)?;
            out.push_str("The flash watch is off.");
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
            let _ = writeln!(out, "Deleted {n} records and every waiting result.");
        }
        FlashWatchCommands::Status => {
            let collected = dir.collect(now_ms, &crate::flash_watch::gather_machine);
            for w in &collected.warnings {
                crate::diagnostics::render_warning(w);
            }
            match dir.consent() {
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
            out.push_str("Nothing is ever sent from this computer. 'spawn-at flash-watch on' prints what is recorded.\n");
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
    }
    Ok(out)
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

/// [`run_with`] on the user's own folder, printing to stdout.
pub fn run_flash_watch(args: FlashWatchArgs) -> Result<(), String> {
    let dir = FlashWatchDir::from_env().ok_or_else(no_dir)?;
    print!("{}", run_with(&dir, args, crate::flash_watch::now_ms())?);
    Ok(())
}

/// The install question, asked by `spawn-at install` in a terminal on a backend with the GNOME
/// extension. Asked only when no choice is stored yet (or a yes was given to an older notice), so
/// a reinstall or an update never asks again and never changes an earlier answer. The default is
/// no, and a no is stored too. Errors are printed as warnings.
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
            Err(e) => crate::diagnostics::render_warning(&format!(
                "Could not turn the flash watch on: {e}"
            )),
        }
    } else {
        // Store the "no", so the question is not asked at the next install either.
        let off = spawn_at_core::flash_watch::Consent {
            enabled: false,
            notice_version: NOTICE_VERSION,
            since_unix_ms: crate::flash_watch::now_ms(),
        };
        if let Err(e) = dir.store_consent(&off) {
            crate::diagnostics::render_warning(&format!("Could not save the answer: {e}"));
        }
        println!("The flash watch stays off. Turn it on later with: spawn-at flash-watch on");
    }
}

#[cfg(test)]
mod tests;
