//! The end of a run: the question about logging out (or reloading the X11 Shell), the advice
//! about it, and the log-out itself.
//!
//! A log-out ends the user's session, so it must be the very last thing a run does, and the
//! question about it must be the very last prompt: after every other prompt, write and message.
//! The steps of a run therefore only *record* what they know ([`record`]); [`finish`] is called
//! once, as the last statement of the run, and then asks (in a terminal), prints the advice, and
//! only then performs the action. A step that fails ends the run (`exit(1)` or an `Err`) without
//! calling [`finish`], so a failure never asks and never logs the user out.
//!
//! The decision is a pure function of what was recorded and the answer ([`install_outcome`], [`uninstall_outcome`], [`update_outcome`]); the
//! asking, printing and performing go through [`SessionOps`] so tests can record the order.

use std::sync::Mutex;

/// What to do to the session once everything else is done.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    /// Log out (Wayland). `announce` is printed right before.
    LogOut { announce: &'static str },
    /// Reload GNOME Shell in place (X11).
    ReloadShellX11,
}

/// The advice printed at the end instead of an action.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Advice {
    /// Green: the running Shell already loaded exactly these files.
    NoLogoutNeeded,
    /// Yellow warning to log out later. `flag_note` adds the line naming the flag (headless runs).
    LogOutLater { flag_note: bool },
    /// X11 install without a reload: how to reload by hand.
    ReloadLater,
    /// Uninstall on Wayland without a log-out.
    LogoutSkipped,
    /// Uninstall on X11 without a reload.
    ReloadSkipped,
}

/// The sentence of the yellow warning (kept word for word).
pub const LOGOUT_WARNING: &str =
    "If the extension is not immediately active, log out and back in to complete loading.";

/// Which flow recorded the decision.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Flow {
    /// `not_needed`: the facts of logout.rs say the running Shell already loaded these files.
    Install {
        not_needed: bool,
        headless: bool,
    },
    Uninstall,
    Update,
}

/// How the yes/no is obtained.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    /// Ask at the end (interactive run, no explicit flag).
    Ask,
    /// Decided by flags (headless run, `--no-action`, an explicit log-out flag): no question.
    Flag(bool),
}

/// What a flow recorded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pending {
    pub flow: Flow,
    pub is_wayland: bool,
    pub decision: Decision,
}

/// The question asked at the end: two items, the second element says whether picking it means
/// "yes, log out / reload".
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Question {
    pub prompt: &'static str,
    /// Plain text printed above the question (the explanation that does not fit in it).
    pub note: &'static str,
    pub items: [(&'static str, bool); 2],
    pub default: usize,
}

/// The question for a flow and session type. Wayland: default No (a log-out closes every app).
/// X11: default Yes (the reload keeps the apps open). The texts are in `prompts.rs`.
pub fn question(flow: Flow, is_wayland: bool) -> Question {
    use crate::prompts::*;
    if is_wayland {
        Question {
            prompt: PROMPT_LOGOUT,
            note: if flow == Flow::Update {
                NOTE_LOGOUT_UPDATE
            } else {
                NOTE_LOGOUT
            },
            items: [(ITEMS_LOGOUT[0], false), (ITEMS_LOGOUT[1], true)],
            default: 0,
        }
    } else {
        Question {
            prompt: PROMPT_RELOAD,
            note: NOTE_RELOAD,
            items: [(ITEMS_RELOAD[0], true), (ITEMS_RELOAD[1], false)],
            default: 0,
        }
    }
}

/// How the question is asked, the advice printed and the action performed.
pub trait SessionOps {
    /// Starts a block of output (the blank line between blocks).
    fn block_start(&mut self);
    fn say(&mut self, text: &str);
    fn success(&mut self, text: &str);
    fn warning(&mut self, text: &str);
    /// Shows the question; `None` when it cannot be shown (then the answer is No).
    fn ask(&mut self, question: &Question) -> Option<bool>;
    fn log_out(&mut self);
    fn reload_shell_x11(&mut self);
}

/// The session outcome of `install`: `restart` is the answer or flag (log out on Wayland,
/// reload on X11), `logout_not_needed` the result of the facts in `logout.rs`.
pub fn install_outcome(
    is_wayland: bool,
    restart: bool,
    logout_not_needed: bool,
    headless: bool,
) -> (Option<Action>, Option<Advice>) {
    if restart {
        let action = if is_wayland {
            Action::LogOut {
                announce: "Logging out to complete GNOME Shell extension initialization...",
            }
        } else {
            Action::ReloadShellX11
        };
        return (Some(action), None);
    }
    let advice = if !is_wayland {
        Advice::ReloadLater
    } else if logout_not_needed {
        Advice::NoLogoutNeeded
    } else {
        Advice::LogOutLater {
            flag_note: headless,
        }
    };
    (None, Some(advice))
}

/// The session outcome of `uninstall`.
pub fn uninstall_outcome(is_wayland: bool, restart: bool) -> (Option<Action>, Option<Advice>) {
    if restart {
        let action = if is_wayland {
            Action::LogOut {
                announce: "Logging out to complete uninstallation...",
            }
        } else {
            Action::ReloadShellX11
        };
        return (Some(action), None);
    }
    (
        None,
        Some(if is_wayland {
            Advice::LogoutSkipped
        } else {
            Advice::ReloadSkipped
        }),
    )
}

/// The session outcome of the upgrade done by `update`: an action only when asked for.
pub fn update_outcome(is_wayland: bool, restart: bool) -> (Option<Action>, Option<Advice>) {
    let action = restart.then_some(if is_wayland {
        Action::LogOut {
            announce: "Logging out to complete GNOME Shell extension upgrade...",
        }
    } else {
        Action::ReloadShellX11
    });
    (action, None)
}

/// How the yes/no of a flow is obtained. `flag_restart` is `should_restart(is_wayland)` of the
/// install or uninstall flags.
///
/// - not interactive: the flags decide, no question;
/// - interactive with `--no-action`: No, no question;
/// - interactive on Wayland with `--gnome-wayland-logout`: Yes, no question (the default of that
///   flag is false, so true was asked for; on X11 the reload flag defaults to true and says
///   nothing about what the user wants, so the question is asked);
/// - otherwise: asked at the end.
pub fn decision(
    interactive: bool,
    is_wayland: bool,
    no_action: bool,
    wayland_logout_flag: bool,
    flag_restart: bool,
) -> Decision {
    if !interactive {
        Decision::Flag(flag_restart)
    } else if no_action {
        Decision::Flag(false)
    } else if is_wayland && wayland_logout_flag {
        Decision::Flag(true)
    } else {
        Decision::Ask
    }
}

/// What `uninstall` records. The removal phase of a clean install (and `--no-action`) records
/// nothing, so it can neither ask nor say anything: the install that follows decides, once.
pub fn uninstall_pending(is_wayland: bool, decision: Decision, no_action: bool) -> Option<Pending> {
    (!no_action).then_some(Pending {
        flow: Flow::Uninstall,
        is_wayland,
        decision,
    })
}

/// Pending end-of-run state.
#[derive(Debug, Default)]
pub struct Session {
    pending: Option<Pending>,
}

impl Session {
    /// Nothing recorded yet.
    pub const fn new() -> Self {
        Session { pending: None }
    }

    /// Remembers what [`Session::finish`] has to ask about; a later call replaces an earlier one.
    pub fn record(&mut self, pending: Pending) {
        self.pending = Some(pending);
    }

    /// Asks the question if one is due (the last prompt of the run), prints the advice, then
    /// performs the action, which is the last thing that happens. Forgets what was recorded, so
    /// a second call does nothing.
    pub fn finish(&mut self, ops: &mut dyn SessionOps) {
        let Some(p) = self.pending.take() else {
            return;
        };
        // Feature 1: the running Shell already loaded these files, so nothing is asked.
        let not_needed = matches!(
            p.flow,
            Flow::Install {
                not_needed: true,
                ..
            }
        ) && p.is_wayland;
        let restart = match p.decision {
            Decision::Flag(b) => b,
            Decision::Ask if not_needed => false,
            Decision::Ask => {
                ops.block_start();
                let q = question(p.flow, p.is_wayland);
                ops.say(q.note);
                ops.ask(&q).unwrap_or(false)
            }
        };
        let (action, advice) = match p.flow {
            Flow::Install {
                not_needed,
                headless,
            } => install_outcome(p.is_wayland, restart, not_needed, headless),
            Flow::Uninstall => uninstall_outcome(p.is_wayland, restart),
            Flow::Update => update_outcome(p.is_wayland, restart),
        };
        if let Some(advice) = advice {
            ops.block_start();
            match advice {
                Advice::NoLogoutNeeded => ops.success(
                    "No log-out needed: the extension files are unchanged and the running GNOME Shell has already loaded them.",
                ),
                Advice::LogOutLater { flag_note } => {
                    if flag_note {
                        ops.say("Wayland session logout skipped (--gnome-wayland-logout=false).");
                    }
                    ops.warning(LOGOUT_WARNING);
                }
                Advice::ReloadLater => {
                    ops.say("GNOME Shell reload skipped (--gnome-x11-reload=false).");
                    ops.say("You can reload the shell anytime on X11 by pressing Alt+F2, typing 'r', and pressing Enter.");
                }
                // No flag is named: the same advice follows a "No" at the question and a headless
                // run whose flag is only the default, so the user may have passed none.
                Advice::LogoutSkipped => ops.say("Wayland session logout skipped."),
                Advice::ReloadSkipped => ops.say("GNOME Shell reload skipped."),
            }
        }
        match action {
            Some(Action::LogOut { announce }) => {
                ops.block_start();
                ops.say(announce);
                ops.log_out();
            }
            Some(Action::ReloadShellX11) => {
                ops.block_start();
                ops.reload_shell_x11();
            }
            None => {}
        }
    }
}

static SESSION: Mutex<Session> = Mutex::new(Session::new());

/// Records what a flow knows, for [`finish`]. Does not ask, print or act.
pub fn record(pending: Pending) {
    SESSION
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .record(pending);
}

/// Asks (if due), prints the advice and performs the action. Call it once, as the last
/// statement of the run.
pub fn finish() {
    let mut s = SESSION.lock().unwrap_or_else(|e| e.into_inner());
    s.finish(&mut RealOps);
}

/// The real prompt, output and the real log-out / reload.
struct RealOps;

impl SessionOps for RealOps {
    fn block_start(&mut self) {
        crate::ui::block_start();
    }
    fn say(&mut self, text: &str) {
        println!("{text}");
    }
    fn success(&mut self, text: &str) {
        crate::ui::println_success(text);
    }
    fn warning(&mut self, text: &str) {
        crate::ui::println_warning(text);
    }
    fn ask(&mut self, q: &Question) -> Option<bool> {
        let labels: Vec<&str> = q.items.iter().map(|i| i.0).collect();
        let picked = dialoguer::Select::new()
            .with_prompt(q.prompt)
            .items(&labels)
            .default(q.default)
            .interact()
            .ok()?;
        Some(q.items[picked].1)
    }
    fn log_out(&mut self) {
        crate::platform::session_actions().log_out();
    }
    fn reload_shell_x11(&mut self) {
        crate::platform::session_actions().reload_shell();
    }
}

#[cfg(test)]
mod tests;
