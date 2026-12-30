//! The handlers of the window subcommands (`spawn`, `transform`, `query`, `focus`, `defocus`,
//! `maximize`, `minimize`, `restore`, `close`, plus `config`) and the helpers they share: window
//! matching by hint (`matches_target`, `match_window_app_hint`) and the polling waits
//! (`wait_for_spawn`, `wait_for_state_change`, `settle_window_geometry`).
//!
//! Handlers reach the compositor only through the `platform` traits (`CompositorBackend`,
//! `WindowQuery`) and name no display server. The one Linux-only call is the process-tree check
//! `platform::linux::is_process_descendant`, behind `cfg(target_os = "linux")`. Nothing here
//! parses arguments (that is `cli`) or exits the process (that is `main`).

pub mod config;
pub mod focus;
pub mod lifecycle;
pub mod query;
pub mod spawn;
pub mod transform;

pub use config::run_config;
pub use focus::{run_defocus, run_focus};
#[cfg(test)]
pub use lifecycle::run_close_with_timeout;
pub use lifecycle::{run_close, run_maximize, run_minimize, run_restore};
pub use query::run_query;
pub use spawn::run_spawn;
#[cfg(test)]
pub use spawn::run_spawn_with;
pub use transform::run_transform;

#[cfg(test)]
use crate::platform::CompositorBackend;
use crate::platform::{DriverError, WindowMetadata};
use std::time::{Duration, Instant};

/// The window state that [`wait_for_state_change`] waits for.
#[derive(Debug, Clone, PartialEq)]
pub enum ExpectedState {
    /// Position and size match; a `None` field is not compared and a `Some` field matches within
    /// 4 px.
    Geometry {
        x: Option<i32>,
        y: Option<i32>,
        w: Option<u32>,
        h: Option<u32>,
    },
    /// `WindowMetadata::focused` equals the boolean.
    Focused(bool),
    /// `WindowMetadata::maximized` equals the boolean.
    Maximized(bool),
    /// `WindowMetadata::minimized` equals the boolean. `Minimized(true)` is also met when a window
    /// that was listed earlier is no longer in the window list.
    Minimized(bool),
    /// Neither maximized nor minimized.
    Restored,
}

/// Whether `win` is the window that `target_id` names. An empty `target_id` matches nothing.
///
/// `target_id` is tried, in order, as: `pid:class` (split at the first `:`, each half matched on
/// its own), a window id (u64), a PID (equal to the window's PID, or, on Linux, a process the
/// window's PID descends from), then an app hint for the window's class and title (see
/// [`match_window_app_hint`]). A number is tried as both id and PID, so `1234` matches window id
/// 1234 and PID 1234.
pub fn matches_target(win: &WindowMetadata, target_id: &str) -> bool {
    if target_id.is_empty() {
        return false;
    }

    // Support composite target hints like "1234:gedit" (e.g. from spawn)
    if let Some((pid_part, class_part)) = target_id.split_once(':') {
        if matches_target(win, pid_part) {
            return true;
        }
        if matches_target(win, class_part) {
            return true;
        }
    }

    // Exact ID match
    if let Ok(id_val) = target_id.parse::<u64>() {
        if win.id == Some(id_val) {
            return true;
        }
    }

    // Direct PID or descendant PID match
    if let Ok(pid_val) = target_id.parse::<u32>() {
        if win.pid == Some(pid_val) {
            return true;
        }
        #[cfg(target_os = "linux")]
        if let Some(win_pid) = win.pid {
            if crate::platform::linux::is_process_descendant(win_pid, pid_val) {
                return true;
            }
        }
    }

    // Class / title match using app hint matching logic
    match_window_app_hint(target_id, &win.class, &win.title)
}

/// Whether `app_hint` names a window with class `win_class` and title `win_title`, compared
/// case-insensitively. An empty hint or `*` matches every window.
///
/// Besides an exact class match it accepts: the last dot segment of the hint or of the class
/// (`org.gnome.Calculator` and `calculator`); reverse-DNS tails joined by `-` or nothing
/// (`org.gnome.Terminal` and `gnome-terminal`); a `-server`, `.server`, `-daemon`, `.daemon` or
/// `-service` suffix on either side (`gnome-terminal-server` and `gnome-terminal`); and the hint
/// appearing anywhere in the title. That last rule is loose: a short hint matches any window whose
/// title contains it.
pub fn match_window_app_hint(app_hint: &str, win_class: &str, win_title: &str) -> bool {
    let hint = app_hint.trim();
    if hint.is_empty() || hint == "*" {
        return true;
    }

    let hint_lower = hint.to_lowercase();
    let class_lower = win_class.trim().to_lowercase();
    let title_lower = win_title.trim().to_lowercase();

    // 1. Direct class match
    if class_lower == hint_lower {
        return true;
    }

    // 2. Reverse-DNS last segment match (e.g. "org.gnome.Calculator" <-> "calculator")
    if let Some(last) = class_lower.split('.').next_back() {
        if !last.is_empty() && last == hint_lower {
            return true;
        }
    }
    if let Some(last) = hint_lower.split('.').next_back() {
        if !last.is_empty() && last == class_lower {
            return true;
        }
    }

    // 3. Title substring match
    if !hint_lower.is_empty() && title_lower.contains(&hint_lower) {
        return true;
    }

    // 4. Dot-separated multi-segment match for reverse-DNS vs hyphenated WM_CLASS
    // (e.g., "org.gnome.Terminal" dot segments ["org", "gnome", "terminal"]
    // matching last two segments joined as "gnome-terminal" or "gnometerminal")
    let hint_dots: Vec<&str> = hint_lower.split('.').collect();
    let class_dots: Vec<&str> = class_lower.split('.').collect();

    if hint_dots.len() > 1 {
        for start in 1..hint_dots.len() {
            let trailing_hyphen = hint_dots[start..].join("-");
            let trailing_concat = hint_dots[start..].join("");
            if trailing_hyphen == class_lower || trailing_concat == class_lower.replace('-', "") {
                return true;
            }
        }
    }

    if class_dots.len() > 1 {
        for start in 1..class_dots.len() {
            let trailing_hyphen = class_dots[start..].join("-");
            let trailing_concat = class_dots[start..].join("");
            if trailing_hyphen == hint_lower || trailing_concat == hint_lower.replace('-', "") {
                return true;
            }
        }
    }

    // 5. Launcher daemon suffix normalization (e.g., "gnome-terminal-server" vs "gnome-terminal")
    let base_hint = strip_daemon_suffix(&hint_lower);
    let base_class = strip_daemon_suffix(&class_lower);

    if base_hint != hint_lower || base_class != class_lower {
        if base_hint == class_lower || hint_lower == base_class || base_hint == base_class {
            return true;
        }
        if let Some(last) = base_class.split('.').next_back() {
            if !last.is_empty() && last == base_hint {
                return true;
            }
        }
        if let Some(last) = base_hint.split('.').next_back() {
            if !last.is_empty() && last == base_class {
                return true;
            }
        }
    }

    false
}

// Removes one trailing `-server`, `.server`, `-daemon`, `.daemon` or `-service`, the first that
// fits in that order; returns `s` unchanged when none does.
fn strip_daemon_suffix(s: &str) -> &str {
    s.strip_suffix("-server")
        .or_else(|| s.strip_suffix(".server"))
        .or_else(|| s.strip_suffix("-daemon"))
        .or_else(|| s.strip_suffix(".daemon"))
        .or_else(|| s.strip_suffix("-service"))
        .unwrap_or(s)
}

/// The first window that was already open before the launch (its id is in `pre_existing_ids`) and
/// is this application's: its class or app id matches `app_hint` by the rules of
/// [`match_window_app_hint`], or its title is the hint itself, ignoring case. A title that only
/// contains the hint does not count, unlike for a new window: the terminal that ran
/// `spawn-at spawn gnome-calculator` shows the command in its title (#92). `None` for an empty
/// hint; `*` matches any old window.
pub fn find_reused_window<'a>(
    windows: &'a [WindowMetadata],
    pre_existing_ids: &std::collections::HashSet<u64>,
    app_hint: &str,
) -> Option<&'a WindowMetadata> {
    let hint = app_hint.trim();
    if hint.is_empty() {
        return None;
    }
    // With an empty title, `match_window_app_hint` applies its class rules alone.
    windows.iter().find(|w| {
        w.id.is_some_and(|id| pre_existing_ids.contains(&id))
            && (match_window_app_hint(hint, &w.class, "")
                || w.app_id
                    .as_ref()
                    .is_some_and(|aid| match_window_app_hint(hint, aid, ""))
                || w.title.trim().eq_ignore_ascii_case(hint))
    })
}

/// Polls `driver.get_windows()` every 50 ms until a mapped window (`w > 0 && h > 0`) belonging to
/// the spawned process appears, or `timeout` expires. Awaiting it does not block the thread.
///
/// A window is a candidate when its id is not in `pre_existing_ids` (a window without an id counts
/// as new) and one of these holds: its PID is `child_pid` or, on Linux, a descendant of it;
/// `startup_id` (when not empty) is contained in its title or class; or `app_hint` matches its
/// class, title or app id (see [`match_window_app_hint`]). An empty or `*` hint accepts any new
/// window. If no new window qualifies, any window with `child_pid` or a descendant of it as PID is
/// accepted even if its id is in `pre_existing_ids`.
///
/// On timeout it returns `DriverError::Execution` when an old window is the application's by
/// [`find_reused_window`] (the application reused a window; a diagnostic is also rendered), else
/// `DriverError::TargetNotFound`. A failing `get_windows` is treated as an empty list.
pub async fn wait_for_spawn<Q: crate::platform::capability::WindowQuery + ?Sized>(
    driver: &Q,
    child_pid: u32,
    app_hint: &str,
    startup_id: &str,
    pre_existing_ids: &std::collections::HashSet<u64>,
    timeout: Duration,
) -> Result<WindowMetadata, DriverError> {
    let start = Instant::now();
    let poll_interval = Duration::from_millis(50);

    let app_hint_clean = app_hint.trim();
    let startup_id_clean = startup_id.trim();

    while start.elapsed() < timeout {
        let windows = driver.get_windows().await.unwrap_or_default();

        // 1. Look for a newly created window (ID not in pre_existing_ids)
        let new_win = windows.iter().find(|w| {
            let is_new = w.id.is_none_or(|id| !pre_existing_ids.contains(&id));
            if !is_new {
                return false;
            }

            // Direct PID or descendant PID match
            if let Some(win_pid) = w.pid {
                if win_pid == child_pid {
                    return true;
                }
                #[cfg(target_os = "linux")]
                if crate::platform::linux::is_process_descendant(win_pid, child_pid) {
                    return true;
                }
            }

            // Startup notification / entry key substring match in title or class
            if !startup_id_clean.is_empty()
                && (w.title.contains(startup_id_clean) || w.class.contains(startup_id_clean))
            {
                return true;
            }

            // Application hint match (class exact, reverse-DNS suffix, daemon suffix, app_id, or title substring)
            if !app_hint_clean.is_empty() && app_hint_clean != "*" {
                if match_window_app_hint(app_hint_clean, &w.class, &w.title) {
                    return true;
                }
                if let Some(ref app_id) = w.app_id {
                    if match_window_app_hint(app_hint_clean, app_id, &w.title) {
                        return true;
                    }
                }
            }

            // If wildcard or no app hint, any new mapped window is accepted
            app_hint_clean.is_empty() || app_hint_clean == "*"
        });

        // 2. Fallback: If no new window by ID was detected, check if any window matches direct PID
        let candidate = new_win.or_else(|| {
            windows.iter().find(|w| {
                if let Some(win_pid) = w.pid {
                    if win_pid == child_pid {
                        return true;
                    }
                    #[cfg(target_os = "linux")]
                    if crate::platform::linux::is_process_descendant(win_pid, child_pid) {
                        return true;
                    }
                }
                false
            })
        });

        if let Some(win) = candidate {
            if win.w > 0 && win.h > 0 {
                return Ok(win.clone());
            }
        }

        tokio::time::sleep(poll_interval).await;
    }

    // Check if an existing window was activated instead of creating a new window
    let windows = driver.get_windows().await.unwrap_or_default();
    if let Some(existing) = find_reused_window(&windows, pre_existing_ids, app_hint_clean) {
        let diag = crate::diagnostics::Diagnostic::ReusedExistingWindow {
            class: existing.class.clone(),
            title: existing.title.clone(),
            pid: existing.pid,
        };
        crate::diagnostics::render_diagnostic(&diag);
        return Err(DriverError::Execution(
            "Application reused an existing window; not repositioned.".into(),
        ));
    }

    Err(DriverError::TargetNotFound(format!(
        "Window matching app hint '{}' (PID: {}) did not appear within {:?}",
        app_hint, child_pid, timeout
    )))
}

/// Polls `driver.get_windows()` every 50 ms until the first window that [`matches_target`] for
/// `target_id` is in `expected_state`, and returns a copy of it.
///
/// Errors: `DriverError::TargetNotFound` when `timeout` expires first (the message is the same
/// whether no window matched or the state never held). A failing `get_windows` is treated as an
/// empty list. With a zero `timeout` it returns the error without polling.
pub async fn wait_for_state_change<Q: crate::platform::capability::WindowQuery + ?Sized>(
    driver: &Q,
    target_id: &str,
    expected_state: ExpectedState,
    timeout: Duration,
) -> Result<WindowMetadata, DriverError> {
    let start = Instant::now();
    let poll_interval = Duration::from_millis(50);
    let mut last_seen_win: Option<WindowMetadata> = None;

    while start.elapsed() < timeout {
        let windows = driver.get_windows().await.unwrap_or_default();
        let found = windows.iter().find(|w| matches_target(w, target_id));

        if let Some(win) = found {
            last_seen_win = Some(win.clone());

            let satisfied = match expected_state {
                ExpectedState::Geometry { x, y, w, h } => {
                    let x_ok = x.is_none_or(|tx| (win.x - tx).abs() <= 4);
                    let y_ok = y.is_none_or(|ty| (win.y - ty).abs() <= 4);
                    let w_ok = w.is_none_or(|tw| (win.w - tw as i32).abs() <= 4);
                    let h_ok = h.is_none_or(|th| (win.h - th as i32).abs() <= 4);
                    x_ok && y_ok && w_ok && h_ok
                }
                ExpectedState::Focused(exp) => win.focused == exp,
                ExpectedState::Maximized(exp) => win.maximized == exp,
                ExpectedState::Minimized(exp) => win.minimized == exp,
                ExpectedState::Restored => !win.maximized && !win.minimized,
            };

            if satisfied {
                return Ok(win.clone());
            }
        } else if expected_state == ExpectedState::Minimized(true) && last_seen_win.is_some() {
            // Window disappeared from active window list -> satisfied minimized
            if let Some(w) = last_seen_win {
                return Ok(w);
            }
        }

        tokio::time::sleep(poll_interval).await;
    }

    Err(DriverError::TargetNotFound(format!(
        "Window matching '{}' did not satisfy state {:?} within {:?}",
        target_id, expected_state, timeout
    )))
}

/// Polls every 25 ms for the window's rectangle until it satisfies `params`, or `timeout`
/// expires, and returns the last rectangle read (`None` if none was ever read). Running out of
/// time is not an error.
///
/// The rectangle comes from `get_window_rect(window_id)`, falling back to `get_windows()` when
/// that fails or when `window_id` is `None` (the window is then found with [`matches_target`]).
/// Satisfied means: if `params` has a position or an anchor, x and y are each within 1 px of the
/// position that `calculate_rect_from_placement` gives for the window's actual size; if `params`
/// has a size, width and height are each at least the requested ones (larger passes).
pub async fn settle_window_geometry<Q: crate::platform::capability::WindowQuery + ?Sized>(
    backend: &Q,
    window_id: Option<u64>,
    target_id: &str,
    params: &spawn_at_core::geometry::PlacementParams,
    timeout: Duration,
) -> Option<spawn_at_core::geometry::Rect> {
    let start = Instant::now();
    let poll_interval = Duration::from_millis(25);
    let mut last_seen_rect: Option<spawn_at_core::geometry::Rect> = None;

    while start.elapsed() < timeout {
        let current_rect = if let Some(id) = window_id {
            match backend.get_window_rect(id).await {
                Ok(r) => Some(r),
                Err(_) => backend.get_windows().await.ok().and_then(|wins| {
                    wins.into_iter()
                        .find(|w| w.id == Some(id) || matches_target(w, target_id))
                        .map(|w| spawn_at_core::geometry::Rect {
                            x: w.x,
                            y: w.y,
                            width: w.w as u32,
                            height: w.h as u32,
                        })
                }),
            }
        } else {
            backend.get_windows().await.ok().and_then(|wins| {
                wins.into_iter()
                    .find(|w| matches_target(w, target_id))
                    .map(|w| spawn_at_core::geometry::Rect {
                        x: w.x,
                        y: w.y,
                        width: w.w as u32,
                        height: w.h as u32,
                    })
            })
        };

        if let Some(rect) = current_rect {
            last_seen_rect = Some(rect);

            let has_move = params.pos.is_some() || params.anchor.is_some();
            let mut params_for_actual = params.clone();
            params_for_actual.size = Some((rect.width, rect.height));
            let expected_for_actual = spawn_at_core::geometry::calculate_rect_from_placement(
                &params_for_actual,
                rect.width,
                rect.height,
            );

            let pos_matches = if has_move {
                (rect.x - expected_for_actual.x).abs() <= 1
                    && (rect.y - expected_for_actual.y).abs() <= 1
            } else {
                true
            };

            let size_matches = if let Some(req_size) = params.size {
                rect.width >= req_size.0 && rect.height >= req_size.1
            } else {
                true
            };

            if pos_matches && size_matches {
                return Some(rect);
            }
        }

        tokio::time::sleep(poll_interval).await;
    }

    last_seen_rect
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod state_command_tests;
