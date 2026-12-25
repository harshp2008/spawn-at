//! The handler of `spawn-at spawn`: places the window of a new application before it is shown.
//!
//! The order in `run_spawn_with_watch` is: read the boundary rectangle and fill `PlacementParams` from
//! the flags; build one `Batch` entry keyed by a fresh startup key; record the ids of the windows
//! that exist now; `arm` the backend; start the command with the environment `arm` returned;
//! call `post_spawn`; then, unless `no_wait`, wait for the window (a backend claim signal first,
//! polling `wait_for_spawn` second), re-read its geometry and report it. When the wait ends with
//! no claim (a timeout, or an application that reused an old window), the entry's own arm is
//! withdrawn with `disarm_entry` before the function returns. A single-window app that exited
//! after handing over to its running copy gets a short poll instead of a second full one
//! (`HANDED_OFF_POLL`).
//!
//! Arming is fail-open: if `arm` fails the command is still started, unplaced, with a warning. The
//! JSON printed for `--json` is `SpawnOutputJson`. This module does not decide how a backend
//! intercepts the window; it only calls the `CompositorBackend` methods.

use crate::cli::args::SpawnArgs;
use crate::commands::wait_for_spawn;
use crate::platform::capability::HelperNeed;
use crate::platform::{Armed, CompositorBackend, DriverError, PlacementParams};
use serde::{Deserialize, Serialize};
use spawn_at_core::driver::{Batch, Entry, FocusIntent, Reveal, Urgency};
use spawn_at_core::geometry::{
    check_geometry_diagnostics, resolve_workarea, Anchor, Area, GeometryDiagnostic, Rect,
};
use spawn_at_core::wait_override::WaitOverride;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

/// How long `spawn` still polls after an unanswered claim wait when a single-window app has
/// already exited with status 0 and its window was open before: the running copy took the request.
const HANDED_OFF_POLL: Duration = Duration::from_millis(200);

/// Structured JSON output emitted to stdout when `--json` is supplied to `spawn-at spawn`.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct SpawnOutputJson {
    /// Compositor id of the placed window; `None` when no window was found, or in the early
    /// output printed without waiting.
    pub window_id: Option<u64>,
    /// Final position and size in px; all 0 when no window was found.
    pub x: i32,
    pub y: i32,
    pub w: u32,
    pub h: u32,
    /// `x` and `y` minus the top-left corner of the boundary rectangle (0, 0 for the unbounded
    /// area).
    pub rel_x: i32,
    pub rel_y: i32,
    /// The `--area` value that `rel_x` and `rel_y` are relative to.
    pub area: String,
    /// `raised_w` or `raised_h`, or the backend claim reported the size as raised. Always false
    /// without `--size`.
    pub size_raised: bool,
    /// Final width is strictly larger than the requested width.
    #[serde(default)]
    pub raised_w: bool,
    /// Final height is strictly larger than the requested height.
    #[serde(default)]
    pub raised_h: bool,
    /// The application showed an already existing window instead of a new one; nothing was moved.
    pub reused_existing_window: bool,
    /// How the window was found: `"claim"` (backend signal) or `"poll"` (window list polling, also
    /// used for the output printed without a wait).
    pub source: String,
    /// How the size request ended (protocol 6 extension, native Wayland window). Left out of the
    /// JSON when the extension reported none: an older extension, a legacy-strategy window, a
    /// poll fallback or no `--size`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resize: Option<spawn_at_core::resize_report::ResizeReport>,
}

/// The `_TIME<timestamp>` part of every launch key. The timestamp is 0, the X11 `CurrentTime`
/// ("no timestamp"). GDK (GTK3 and GTK4 on X11) reads the digits after `_TIME` as an X server time
/// and writes it into the new window's `_NET_WM_USER_TIME`; a 13-digit millisecond epoch cut to 32
/// bits is a time weeks ahead of Mutter's clock, and the focus hand-over when that window closes
/// was then refused and aborted GNOME Shell (see CHANGELOG.md, Unreleased). 0 can not be ahead of
/// any clock and GDK treats it the same as a key without the part.
const LAUNCH_KEY_TIME: &str = "_TIME0";

/// The last millisecond value [`launch_key`] handed out in this process.
static LAST_KEY_MS: AtomicU64 = AtomicU64::new(0);

/// `now_ms`, or one more than the last value returned when the clock has not moved on, so two keys
/// built in the same process never share the millisecond field.
fn next_key_ms(last_used: &AtomicU64, now_ms: u64) -> u64 {
    let mut last = last_used.load(Ordering::Relaxed);
    loop {
        let next = now_ms.max(last + 1);
        match last_used.compare_exchange_weak(last, next, Ordering::Relaxed, Ordering::Relaxed) {
            Ok(_) => return next,
            Err(seen) => last = seen,
        }
    }
}

/// `spawn-at-<pid>-<ms>_TIME0`: unique per process (the pid) and per call (the millisecond field).
/// [`LAUNCH_KEY_TIME`] says why the part after `_TIME` is 0. Both drivers pass this string to the
/// child as `DESKTOP_STARTUP_ID` and `XDG_ACTIVATION_TOKEN` and match it against the window's
/// `_NET_STARTUP_ID` (X11) or startup id (GNOME extension).
pub(crate) fn launch_key() -> String {
    let now_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64);
    format_launch_key(std::process::id(), next_key_ms(&LAST_KEY_MS, now_ms))
}

fn format_launch_key(pid: u32, ms: u64) -> String {
    format!("spawn-at-{pid}-{ms}{LAUNCH_KEY_TIME}")
}

/// Runs `spawn-at spawn` with the settings from the user's config file. A file that is missing,
/// unreadable or malformed never fails the spawn: the defaults apply and a warning is printed.
/// For the errors and output see [`run_spawn_with_watch`].
pub async fn run_spawn(
    driver: &(dyn CompositorBackend + Sync),
    spawn_args: SpawnArgs,
    no_wait: bool,
) -> Result<(), DriverError> {
    let store = crate::platform::linux::config_store::LinuxConfigStore::from_env();
    let loaded = spawn_at_core::settings::load(&store);
    let watch = crate::flash_watch::FlashWatchDir::from_env();
    run_spawn_with_watch(driver, spawn_args, no_wait, loaded, watch.as_ref()).await
}

/// [`run_spawn_with_watch`] with no flash watch folder: what every test of the spawn flow uses,
/// so no test reads or writes the real `~/.local/state/spawn-at/flash-watch`.
#[cfg(test)]
pub async fn run_spawn_with(
    driver: &(dyn CompositorBackend + Sync),
    spawn_args: SpawnArgs,
    no_wait: bool,
    loaded: spawn_at_core::settings::Loaded,
) -> Result<(), DriverError> {
    run_spawn_with_watch(driver, spawn_args, no_wait, loaded, None).await
}

/// [`run_spawn`] with the settings already read (`Loaded::default()` is "no config file") and the
/// flash watch folder to use (`None`: no watch).
///
/// Flash watch: when `watch` holds a consent for the current notice and the backend reveals the
/// window itself (`reveal_control`, the GNOME extension), the results of earlier spawns are
/// joined into records first, then this window gets a watch key on its `Uncloak` step and a
/// `pending/<key>.json` once the command has started. Nothing about the watch is printed and a
/// file error never fails the spawn.
///
/// Errors (`DriverError::Execution` unless noted): an empty command; invalid arguments;
/// `--area screen` without the helper it needs; the command could not be started (the armed
/// token is disarmed first).
///
/// Not errors, all returning `Ok(())`: `arm` failing (warning, then the command runs unplaced
/// with no wait); `post_spawn` failing (warning); the window not appearing within the
/// `window_timeout_ms` setting, or the application reusing an old window (a warning or
/// diagnostic, and with `--json` an output with `window_id: null`).
///
/// With `json`, exactly one `SpawnOutputJson` line goes to stdout, except when `arm` failed and
/// `no_wait` is set: then nothing is printed. The child's own stdout and stderr go to
/// `/dev/null` in that case (see [`configure_child_process`]).
pub async fn run_spawn_with_watch(
    driver: &(dyn CompositorBackend + Sync),
    spawn_args: SpawnArgs,
    no_wait: bool,
    loaded: spawn_at_core::settings::Loaded,
    watch: Option<&crate::flash_watch::FlashWatchDir>,
) -> Result<(), DriverError> {
    for warning in &loaded.warnings {
        crate::diagnostics::render_warning(warning);
    }
    let file = loaded.settings;
    let window_timeout = Duration::from_millis(u64::from(
        file.window_timeout_ms
            .unwrap_or(spawn_at_core::settings::WINDOW_TIMEOUT_DEFAULT_MS),
    ));
    if spawn_args.command.is_empty() {
        return Err(DriverError::Execution(
            "No command specified to spawn.".into(),
        ));
    }

    if let Err(e) = spawn_args.validate() {
        return Err(DriverError::Execution(e.into()));
    }

    // 1. Placement parameters. The cursor is read only for `--anchor cursor` / `--monitor cursor`;
    // if that read fails the position falls back to (0, 0) without a message (`transform` returns
    // the error instead).
    let is_cursor_anchor = spawn_args.geometry.anchor == Some(Anchor::Cursor);
    let is_cursor_monitor = spawn_args
        .geometry
        .monitor
        .as_deref()
        .is_some_and(|m| m.eq_ignore_ascii_case("cursor"));
    let needs_cursor = is_cursor_anchor || is_cursor_monitor;
    let (cursor_x, cursor_y) = if needs_cursor {
        driver.get_cursor_position().await.unwrap_or((0, 0))
    } else {
        (0, 0)
    };

    if spawn_args.geometry.area == Area::Screen {
        let need = HelperNeed::ScreenArea;
        if let Some(message) = driver.helper_status(need).await.message(need) {
            return Err(DriverError::Execution(message.into()));
        }
    }

    let is_unbounded = spawn_args.geometry.area == Area::Unbounded;

    // Boundary: an empty rectangle for the unbounded area; otherwise the screen or work area of the
    // monitor chosen from `get_layout` (`--monitor`, default primary). If `get_layout` fails, the
    // monitor or work area list is searched instead ("cursor" when the cursor is needed, else
    // `--monitor`, else "primary"). A failing list or an unresolved monitor gives an empty
    // rectangle, not an error.
    let target_boundary = if is_unbounded {
        Rect::default()
    } else {
        let layout_res = driver.get_layout().await;
        if let Ok(layout) = layout_res {
            let (chosen, fallback) = spawn_at_core::geometry::resolve_monitor_from_layout(
                &layout,
                (cursor_x, cursor_y),
                spawn_args.geometry.monitor.as_deref(),
            );
            if fallback {
                crate::diagnostics::render_debug(
                    "No monitor flagged primary; falling back to monitor index 0.",
                );
            }
            if let Some(m) = chosen {
                if spawn_args.geometry.area == Area::Screen {
                    m.screen.map(Rect::from).unwrap_or_default()
                } else {
                    m.workarea.map(Rect::from).unwrap_or_default()
                }
            } else {
                Rect::default()
            }
        } else {
            let boundary_rects = if spawn_args.geometry.area == Area::Screen {
                driver.get_monitors().await.unwrap_or_default()
            } else {
                driver.get_workareas().await.unwrap_or_default()
            };
            if needs_cursor {
                resolve_workarea(&boundary_rects, (cursor_x, cursor_y), "cursor")
                    .unwrap_or_default()
            } else {
                let mon_str = spawn_args.geometry.monitor.as_deref().unwrap_or("primary");
                resolve_workarea(&boundary_rects, (cursor_x, cursor_y), mon_str).unwrap_or_default()
            }
        }
    };

    let (ref_x, ref_y) = if is_unbounded {
        (0, 0)
    } else {
        (target_boundary.x, target_boundary.y)
    };
    let area_str = spawn_args.geometry.area.to_string();

    // With an anchor the position flag is an offset from the anchor; without one it is absolute.
    let pos_or_offset = spawn_args.geometry.pos_or_offset();
    let (pos, offset) = if spawn_args.geometry.anchor.is_some() {
        (None, pos_or_offset)
    } else {
        (pos_or_offset, None)
    };

    // `--size` needs exactly two values that parse as u32; anything else gives no size here
    // (`validate` is expected to have rejected it already; not verified for every input).
    let size = spawn_args.geometry.size.as_ref().and_then(|s| {
        if s.len() == 2 {
            let w = s[0].parse::<u32>().ok()?;
            let h = s[1].parse::<u32>().ok()?;
            Some((w, h))
        } else {
            None
        }
    });

    let cursor_pos = if needs_cursor {
        Some((cursor_x, cursor_y))
    } else {
        None
    };

    let params = PlacementParams {
        pos,
        offset,
        size,
        anchor: spawn_args.geometry.anchor,
        pivot: spawn_args.geometry.pivot,
        margin: if is_unbounded {
            0
        } else {
            spawn_args.geometry.margin()
        },
        margin_top: if is_unbounded {
            None
        } else {
            spawn_args.geometry.margin_top
        },
        margin_bottom: if is_unbounded {
            None
        } else {
            spawn_args.geometry.margin_bottom
        },
        margin_left: if is_unbounded {
            None
        } else {
            spawn_args.geometry.margin_left
        },
        margin_right: if is_unbounded {
            None
        } else {
            spawn_args.geometry.margin_right
        },
        area: Some(spawn_args.geometry.area),
        cursor_pos,
        workarea: target_boundary,
        clamp: if is_unbounded {
            false
        } else {
            spawn_args.geometry.clamp()
        },
    };

    for diag in check_geometry_diagnostics(&params) {
        match diag {
            GeometryDiagnostic::Oversized { w, h } => {
                crate::diagnostics::render_warning(&format!(
                    "Window is oversized ({w}x{h}); bottom and right margins ignored."
                ));
            }
            GeometryDiagnostic::SubMinimumSize { w, h } => {
                crate::diagnostics::render_info(&format!(
                    "Requested size ({w}x{h}) is below toolkit minimums; window will expand."
                ));
            }
            _ => {}
        }
    }

    // 2. The entry key, see `launch_key`. It is also the `startup_id` that `wait_for_spawn` looks
    // for in a window's title or class.
    let entry_key = launch_key();

    let app_hint = spawn_args
        .class
        .clone()
        .unwrap_or_else(|| driver.resolve_id(&spawn_args.command, None));

    // Developer override of the resize wait (hidden --wait-strategy / --wait-cap-ms). A bad value
    // is dropped with a warning; the spawn goes on with the rest.
    // A flag beats the config file; with neither, `wait` is `WaitOverride::default()` and the
    // instruction carries no extra field.
    let (wait_flags, wait_problems) = spawn_at_core::settings::wait_flags(
        spawn_args.wait_strategy.as_deref(),
        spawn_args.wait_cap_ms.as_deref(),
    );
    for problem in &wait_problems {
        crate::diagnostics::render_warning(problem);
    }
    let wait: WaitOverride = spawn_at_core::settings::wait_override(&wait_flags, &file);

    // Opt-in flash watch (see the doc comment above): off unless the user said yes.
    let flash = watch
        .filter(|_| driver.capabilities().reveal_control)
        .filter(|w| w.is_on())
        .map(|w| {
            let now = crate::flash_watch::now_ms();
            w.collect(now, &crate::flash_watch::gather_machine);
            // Sending on and records waiting: a separate process sends them; this spawn goes on.
            crate::flash_send::maybe_start_background(w, now);
            (w, crate::flash_watch::new_key(), now)
        });

    // One batch with one entry. Fixed values: id 1, reveal together, exclusive focus, normal
    // urgency, 15000 ms deadline (not the `window_timeout_ms` setting, which only bounds the
    // waits below).
    let batch = Batch {
        id: 1,
        entries: vec![Entry {
            key: entry_key.clone(),
            app_hint: app_hint.clone(),
            placement: params.clone(),
            wait,
            flash_watch: flash.as_ref().map(|(_, key, _)| key.clone()),
        }],
        reveal: Reveal::Together,
        focus: FocusIntent::Exclusive,
        urgency: Urgency::Normal,
        deadline: Duration::from_millis(15000),
    };

    // Ids of the windows open now, so `wait_for_spawn` can tell a new window from an old one. A
    // failing `get_windows` gives an empty set.
    let pre_existing_ids: std::collections::HashSet<u64> = driver
        .get_windows()
        .await
        .unwrap_or_default()
        .into_iter()
        .filter_map(|w| w.id)
        .collect();

    // 3. Subscribe to the claim signal before `arm`, so a claim that arrives right after arming
    // is not missed. A backend without one, or an error, gives `None`.
    let claim_waiter = driver.prepare_claim_wait(&app_hint).await.ok().flatten();

    // 4. Arm the backend. A failure only warns: the command is started anyway, unplaced.
    let armed_opt = match driver.arm(batch.clone()).await {
        Ok(a) => Some(a),
        Err(e) => {
            crate::diagnostics::render_warning(&format!(
                "Placement arming failed [driver: {}]: {}. Launching application without placement.",
                driver.name(),
                e
            ));
            None
        }
    };

    // 5. Start the command with the environment variables `arm` returned. The child is never
    // waited for.
    let mut cmd = std::process::Command::new(&spawn_args.command[0]);
    cmd.args(&spawn_args.command[1..]);
    if let Some(ref armed) = armed_opt {
        for (k, v) in &armed.launch_env {
            cmd.env(k, v);
        }
    }
    configure_child_process(&mut cmd, spawn_args.json);

    let mut child = match cmd.spawn() {
        Ok(child) => child,
        Err(e) => {
            if let Some(ref armed) = armed_opt {
                if let Some(ref token) = armed.token {
                    let _ = driver.disarm(token).await;
                }
            }
            return Err(DriverError::Execution(
                format!("Failed to spawn command '{}': {}", spawn_args.command[0], e).into(),
            ));
        }
    };

    // The command started: record what the flash watch will need to join with the result. Only
    // the command's file name is kept, never its path or arguments.
    if let Some((w, key, now)) = &flash {
        let _ = w.write_pending(&spawn_at_core::flash_watch::SpawnContext {
            key: key.clone(),
            unix_ms: *now,
            app: crate::flash_watch::app_name(&spawn_args.command),
            spawn_at_version: crate::flash_watch::spawn_at_version(),
            backend: driver.name().to_string(),
            requested_size: params.size,
            // The spelling the user types (`top-right`), from clap.
            anchor: spawn_args.geometry.anchor.and_then(|a| {
                clap::ValueEnum::to_possible_value(&a).map(|v| v.get_name().to_string())
            }),
        });
    }

    // Arm failed, `--json`, waiting allowed: print the placeholder line (id null, geometry 0,
    // source "poll") right away. No wait follows, because the block below needs an armed backend.
    if armed_opt.is_none() && spawn_args.json && !no_wait {
        let output = SpawnOutputJson {
            window_id: None,
            x: 0,
            y: 0,
            w: 0,
            h: 0,
            rel_x: 0 - ref_x,
            rel_y: 0 - ref_y,
            area: area_str.clone(),
            size_raised: false,
            raised_w: false,
            raised_h: false,
            reused_existing_window: false,
            source: "poll".to_string(),
            resize: None,
        };
        println!("{}", serde_json::to_string(&output).unwrap());
    }

    if let Some(ref _armed) = armed_opt {
        // Backend hook that runs after the child exists, with its pid and the batch. What it does
        // is up to the backend.
        if let Err(e) = driver.post_spawn(child.id(), &batch).await {
            crate::diagnostics::render_warning(&format!("Window post-spawn hook failed: {}", e));
        }

        // `--no-wait --json`: the same placeholder line, then the function returns.
        if no_wait && spawn_args.json {
            let output = SpawnOutputJson {
                window_id: None,
                x: 0,
                y: 0,
                w: 0,
                h: 0,
                rel_x: 0 - ref_x,
                rel_y: 0 - ref_y,
                area: area_str.clone(),
                size_raised: false,
                raised_w: false,
                raised_h: false,
                reused_existing_window: false,
                source: "poll".to_string(),
                resize: None,
            };
            println!("{}", serde_json::to_string(&output).unwrap());
        }

        if !no_wait {
            let mut claim_result: Option<(u64, Rect, bool)> = None;
            let mut claim_resize: Option<spawn_at_core::resize_report::ResizeReport> = None;

            // Claim first, up to `window_timeout`. An `Execution` error (the backend reported a
            // failed placement) is printed as a warning; any other error, including a timeout,
            // is silent. Both fall back to polling, which waits up to `window_timeout` again,
            // or only `HANDED_OFF_POLL` when the program has handed over to a running copy.
            let mut claim_waited_out = false;
            if let Some(mut waiter) = claim_waiter {
                let waiting_since = std::time::Instant::now();
                match waiter.wait_claim(window_timeout).await {
                    Ok(claim) => {
                        claim_resize = claim.resize.clone();
                        claim_result = Some((
                            claim.window_id,
                            Rect {
                                x: claim.x,
                                y: claim.y,
                                width: claim.w,
                                height: claim.h,
                            },
                            claim.size_raised,
                        ));
                    }
                    Err(DriverError::Execution(e)) => {
                        crate::diagnostics::render_warning(&e.to_string());
                    }
                    Err(_) => {
                        // Claim signal timed out or was not received for this specific target;
                        // fall back to polling below. A signal stream that ended early returns
                        // at once, so the time tells the two apart.
                        claim_waited_out = waiting_since.elapsed() >= window_timeout;
                    }
                }
            }

            let source = if claim_result.is_some() {
                "claim"
            } else {
                "poll"
            };

            let (win_id, mut final_rect, size_raised) = match claim_result {
                Some((id, rect, raised)) => (Some(id), rect, raised),
                None => {
                    // A single-window app that is already open (a popup run again) gets the
                    // request handed to its running copy: the new process exits with status 0
                    // and no window comes. Waiting a second time only delays the withdrawal of
                    // our registration (#92). An app that does not declare one window can exit
                    // the same way and open a new one later, so it keeps both waits.
                    let handed_off = claim_waited_out
                        && driver.opens_one_window(&app_hint)
                        && matches!(child.try_wait(), Ok(Some(status)) if status.success())
                        && crate::commands::find_reused_window(
                            &driver.get_windows().await.unwrap_or_default(),
                            &pre_existing_ids,
                            &app_hint,
                        )
                        .is_some();
                    let poll_timeout = if handed_off {
                        HANDED_OFF_POLL.min(window_timeout)
                    } else {
                        window_timeout
                    };
                    match wait_for_spawn(
                        driver,
                        child.id(),
                        &app_hint,
                        &entry_key,
                        &pre_existing_ids,
                        poll_timeout,
                    )
                    .await
                    {
                        Ok(w) => {
                            // Found by polling, not by a claim: if the extension never claimed
                            // for us, the registration would otherwise wait out its 15 s.
                            withdraw_arm(driver, armed_opt.as_ref(), &entry_key).await;
                            let id = w.id;
                            (
                                id,
                                Rect {
                                    x: w.x,
                                    y: w.y,
                                    width: w.w as u32,
                                    height: w.h as u32,
                                },
                                false,
                            )
                        }
                        Err(e) => {
                            // No window was claimed or found, whether it timed out or the app
                            // reused an old window: withdraw our registration now. Left queued
                            // for 15 s, the next show of the app would be placed from it.
                            withdraw_arm(driver, armed_opt.as_ref(), &entry_key).await;
                            // "Reused" is recognised by the text of the error that
                            // `wait_for_spawn` builds, so changing that text changes this.
                            // Either way the command returns `Ok(())`, so a window that never
                            // appeared still gives exit code 0.
                            let is_reused = e.to_string().contains("reused an existing window");
                            if !is_reused {
                                crate::diagnostics::render_warning(&format!(
                                    "Timed out waiting for window to map: {}",
                                    e
                                ));
                            }

                            if spawn_args.json {
                                let (x, y, w, h) = if is_reused {
                                    let windows = driver.get_windows().await.unwrap_or_default();
                                    if let Some(ew) = crate::commands::find_reused_window(
                                        &windows,
                                        &pre_existing_ids,
                                        &app_hint,
                                    ) {
                                        (ew.x, ew.y, ew.w as u32, ew.h as u32)
                                    } else {
                                        (0, 0, 0, 0)
                                    }
                                } else {
                                    (0, 0, 0, 0)
                                };

                                let output = SpawnOutputJson {
                                    window_id: None,
                                    x,
                                    y,
                                    w,
                                    h,
                                    rel_x: x - ref_x,
                                    rel_y: y - ref_y,
                                    area: area_str.clone(),
                                    size_raised: false,
                                    raised_w: false,
                                    raised_h: false,
                                    reused_existing_window: is_reused,
                                    source: "poll".to_string(),
                                    resize: None,
                                };
                                println!("{}", serde_json::to_string(&output).unwrap());
                            }
                            return Ok(());
                        }
                    }
                }
            };

            // Read the geometry again for up to 300 ms until it satisfies `params`
            // (`settle_window_geometry`); the last rectangle seen replaces the claimed or polled
            // one.
            if let Some(settled_rect) = crate::commands::settle_window_geometry(
                driver,
                win_id,
                &app_hint,
                &params,
                Duration::from_millis(300),
            )
            .await
            {
                final_rect = settled_rect;
            }
            if let Some(id) = win_id {
                // If a size, position or anchor was requested and the window is maximized now (the
                // application maximized itself), send `Restore` and the same placement once more,
                // wait 150 ms and re-read the rectangle. Once only; the results of the two calls
                // are ignored.
                let has_explicit_placement =
                    params.size.is_some() || params.pos.is_some() || params.anchor.is_some();
                if has_explicit_placement {
                    if let Ok(windows) = driver.get_windows().await {
                        if let Some(w) = windows.into_iter().find(|w| w.id == Some(id)) {
                            if w.maximized {
                                let _ = driver
                                    .set_window_state(
                                        &id.to_string(),
                                        crate::platform::WindowState::Restore,
                                    )
                                    .await;
                                let _ = driver
                                    .transform_window(
                                        &id.to_string(),
                                        params.clone(),
                                        final_rect.width,
                                        final_rect.height,
                                    )
                                    .await;
                                tokio::time::sleep(Duration::from_millis(150)).await;
                                if let Ok(reasserted_rect) = driver.get_window_rect(id).await {
                                    final_rect = reasserted_rect;
                                }
                            }
                        }
                    }
                }
            }

            // Strictly larger than requested counts as raised. Without `--size` all three are
            // false, even if the claim said `size_raised`.
            let (raised_w, raised_h, size_raised) = if let Some(req) = params.size {
                let rw = final_rect.width > req.0;
                let rh = final_rect.height > req.1;
                (rw, rh, rw || rh || size_raised)
            } else {
                (false, false, false)
            };

            if spawn_args.json {
                let output = SpawnOutputJson {
                    window_id: win_id,
                    x: final_rect.x,
                    y: final_rect.y,
                    w: final_rect.width,
                    h: final_rect.height,
                    rel_x: final_rect.x - ref_x,
                    rel_y: final_rect.y - ref_y,
                    area: area_str.clone(),
                    size_raised,
                    raised_w,
                    raised_h,
                    reused_existing_window: false,
                    source: source.to_string(),
                    resize: claim_resize.map(|r| match params.size {
                        Some((w, h)) => r.with_requested(w, h),
                        None => r,
                    }),
                };
                println!("{}", serde_json::to_string(&output).unwrap());
            }

            crate::diagnostics::verify_and_report_placement(&params, final_rect, None, size_raised);
            if is_unbounded {
                let monitors = driver.get_monitors().await.unwrap_or_default();
                if spawn_at_core::geometry::window_straddles_monitors(final_rect, &monitors) {
                    crate::diagnostics::render_info("Window straddles monitors.");
                }
            }
        }
    }

    Ok(())
}

/// Withdraws this spawn's own registration (`entry_key`, under the token `arm` returned) once the
/// wait for its window ended without a claim, so the next window of the same app is not placed
/// from it. Does nothing when `arm` failed. The result is ignored: the registration expires by
/// itself after 15 s, and `Ok(false)` only means it had already been claimed or had expired.
async fn withdraw_arm(
    driver: &(dyn CompositorBackend + Sync),
    armed: Option<&Armed>,
    entry_key: &str,
) {
    if let Some(token) = armed.and_then(|a| a.token.as_deref()) {
        let _ = driver.disarm_entry(token, entry_key).await;
    }
}

/// Sets up the standard streams of the child and detaches it from this process.
///
/// - stdin is always `/dev/null`.
/// - stdout (and, separately, stderr) is `/dev/null` when `is_json` is true or that stream of
///   this process is not a terminal, so a caller capturing our output (`OUT=$(spawn-at ...)`)
///   is not held open by the app; otherwise the child inherits it.
/// - Detaching is `host().detach_child`; on Linux it calls `setsid()` in the child and falls back
///   to `setpgid(0, 0)` if that fails.
pub fn configure_child_process(cmd: &mut std::process::Command, is_json: bool) {
    use std::io::IsTerminal;

    cmd.stdin(std::process::Stdio::null());

    if is_json || !std::io::stdout().is_terminal() {
        cmd.stdout(std::process::Stdio::null());
    } else {
        cmd.stdout(std::process::Stdio::inherit());
    }

    if is_json || !std::io::stderr().is_terminal() {
        cmd.stderr(std::process::Stdio::null());
    } else {
        cmd.stderr(std::process::Stdio::inherit());
    }

    crate::platform::host().detach_child(cmd);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::{Armed, Batch, ClaimResult, ClaimSubscription, Driver, WindowMetadata};
    use std::sync::{Arc, Mutex};

    struct TestClaimSub;

    #[async_trait::async_trait]
    impl ClaimSubscription for TestClaimSub {
        async fn wait_claim(&mut self, _timeout: Duration) -> Result<ClaimResult, DriverError> {
            Ok(ClaimResult {
                target_id: "test-app".into(),
                success: true,
                window_id: 101,
                x: 100,
                y: 100,
                w: 400,
                h: 300,
                size_raised: false,
                error: String::new(),
                resize: None,
            })
        }
    }

    struct OrderingMockBackend {
        calls: Arc<Mutex<Vec<String>>>,
    }

    #[async_trait::async_trait]
    impl Driver for OrderingMockBackend {
        async fn arm(&self, _batch: Batch) -> Result<Armed, DriverError> {
            self.calls.lock().unwrap().push("arm".into());
            Ok(Armed::default())
        }
    }

    #[async_trait::async_trait]
    impl CompositorBackend for OrderingMockBackend {
        fn name(&self) -> &'static str {
            "OrderingMock"
        }

        fn resolve_id(&self, _command: &[String], _explicit_class: Option<&str>) -> String {
            "test-app".into()
        }

        fn supports_claim_wait(&self) -> bool {
            true
        }

        async fn prepare_claim_wait(
            &self,
            _target_id: &str,
        ) -> Result<Option<Box<dyn ClaimSubscription>>, DriverError> {
            self.calls.lock().unwrap().push("prepare_claim_wait".into());
            Ok(Some(Box::new(TestClaimSub)))
        }

        async fn get_workareas(&self) -> Result<Vec<Rect>, DriverError> {
            Ok(vec![Rect {
                x: 0,
                y: 0,
                width: 1920,
                height: 1080,
            }])
        }

        async fn get_windows(&self) -> Result<Vec<WindowMetadata>, DriverError> {
            Ok(vec![WindowMetadata {
                id: Some(101),
                pid: Some(std::process::id()),
                title: "Test".into(),
                class: "test-app".into(),
                app_id: Some("test-app".into()),
                x: 100,
                y: 100,
                w: 400,
                h: 300,
                focused: true,
                maximized: false,
                minimized: false,
                ..Default::default()
            }])
        }
    }

    #[tokio::test]
    async fn test_subscribe_before_arm_ordering() {
        let calls = Arc::new(Mutex::new(Vec::new()));
        let backend = OrderingMockBackend {
            calls: calls.clone(),
        };

        let args = SpawnArgs {
            geometry: crate::cli::args::GeometryArgs {
                size: Some(vec!["400".into(), "300".into()]),
                ..Default::default()
            },
            command: vec!["true".into()],
            ..Default::default()
        };

        let res = run_spawn_with(&backend, args, false, Default::default()).await;
        assert!(res.is_ok());

        let recorded = calls.lock().unwrap().clone();
        assert_eq!(recorded.len(), 2);
        assert_eq!(recorded[0], "prepare_claim_wait");
        assert_eq!(recorded[1], "arm");
    }

    /// Backend that keeps the batch it was armed with.
    struct BatchRecorder {
        inner: OrderingMockBackend,
        batches: Arc<Mutex<Vec<Batch>>>,
    }

    #[async_trait::async_trait]
    impl Driver for BatchRecorder {
        async fn arm(&self, batch: Batch) -> Result<Armed, DriverError> {
            self.batches.lock().unwrap().push(batch.clone());
            self.inner.arm(batch).await
        }
    }

    #[async_trait::async_trait]
    impl CompositorBackend for BatchRecorder {
        fn name(&self) -> &'static str {
            "BatchRecorder"
        }

        fn resolve_id(&self, command: &[String], explicit_class: Option<&str>) -> String {
            self.inner.resolve_id(command, explicit_class)
        }

        fn supports_claim_wait(&self) -> bool {
            true
        }

        async fn prepare_claim_wait(
            &self,
            target_id: &str,
        ) -> Result<Option<Box<dyn ClaimSubscription>>, DriverError> {
            self.inner.prepare_claim_wait(target_id).await
        }

        async fn get_workareas(&self) -> Result<Vec<Rect>, DriverError> {
            self.inner.get_workareas().await
        }

        async fn get_windows(&self) -> Result<Vec<WindowMetadata>, DriverError> {
            self.inner.get_windows().await
        }
    }

    /// [`BatchRecorder`] that says it reveals windows itself (`reveal_control`), as the GNOME
    /// driver does: the only kind of backend the flash watch runs on.
    struct RevealRecorder(BatchRecorder);

    #[async_trait::async_trait]
    impl Driver for RevealRecorder {
        async fn arm(&self, batch: Batch) -> Result<Armed, DriverError> {
            self.0.arm(batch).await
        }
    }

    #[async_trait::async_trait]
    impl CompositorBackend for RevealRecorder {
        fn name(&self) -> &'static str {
            "RevealRecorder"
        }
        fn capabilities(&self) -> crate::platform::capability::Capabilities {
            crate::platform::capability::Capabilities {
                reveal_control: true,
                ..self.0.capabilities()
            }
        }
        fn resolve_id(&self, command: &[String], explicit_class: Option<&str>) -> String {
            self.0.resolve_id(command, explicit_class)
        }
        fn supports_claim_wait(&self) -> bool {
            true
        }
        async fn prepare_claim_wait(
            &self,
            target_id: &str,
        ) -> Result<Option<Box<dyn ClaimSubscription>>, DriverError> {
            self.0.prepare_claim_wait(target_id).await
        }
        async fn get_workareas(&self) -> Result<Vec<Rect>, DriverError> {
            self.0.get_workareas().await
        }
        async fn get_windows(&self) -> Result<Vec<WindowMetadata>, DriverError> {
            self.0.get_windows().await
        }
    }

    /// Spawns `true` at 400x300 with `watch` and returns the entry's flash watch key. `reveal`
    /// picks [`RevealRecorder`] (true) or the plain [`BatchRecorder`] (false).
    async fn flash_key_of_spawn(
        watch: Option<&crate::flash_watch::FlashWatchDir>,
        reveal: bool,
    ) -> Option<String> {
        let batches = Arc::new(Mutex::new(Vec::new()));
        let rec = BatchRecorder {
            inner: OrderingMockBackend {
                calls: Arc::new(Mutex::new(Vec::new())),
            },
            batches: batches.clone(),
        };
        let args = SpawnArgs {
            geometry: crate::cli::args::GeometryArgs {
                size: Some(vec!["400".into(), "300".into()]),
                ..Default::default()
            },
            command: vec!["/usr/bin/true".into(), "--secret-arg".into()],
            ..Default::default()
        };
        let res = if reveal {
            let b = RevealRecorder(rec);
            run_spawn_with_watch(&b, args, false, Default::default(), watch).await
        } else {
            run_spawn_with_watch(&rec, args, false, Default::default(), watch).await
        };
        assert!(res.is_ok(), "{res:?}");
        let b = batches.lock().unwrap();
        b[0].entries[0].flash_watch.clone()
    }

    #[tokio::test]
    async fn test_flash_watch_key_and_pending_only_when_on_and_the_backend_reveals() {
        let root = std::env::temp_dir().join(format!("spawn-at-fwspawn-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let dir = crate::flash_watch::FlashWatchDir {
            root: root.join("flash-watch"),
        };
        // No folder, or a folder with no yes: no key, nothing written.
        assert_eq!(flash_key_of_spawn(None, true).await, None);
        assert_eq!(flash_key_of_spawn(Some(&dir), true).await, None);
        assert!(
            !dir.root.exists(),
            "a spawn with the watch off creates no folder"
        );

        dir.turn_on().unwrap();
        // On, but a backend that does not reveal windows itself (Sway, X11): no key.
        assert_eq!(flash_key_of_spawn(Some(&dir), false).await, None);

        let key = flash_key_of_spawn(Some(&dir), true).await.expect("a key");
        assert!(key.starts_with("fw-"), "{key}");
        let pending = std::fs::read_to_string(dir.root.join("pending").join(format!("{key}.json")))
            .expect("the pending file of the spawn");
        let ctx: spawn_at_core::flash_watch::SpawnContext = serde_json::from_str(&pending).unwrap();
        assert_eq!(ctx.app, "true", "only the file name of the command");
        assert!(!pending.contains("secret-arg") && !pending.contains("/usr/bin"));
        assert_eq!(ctx.backend, "RevealRecorder");
        assert_eq!(ctx.requested_size, Some((400, 300)));
        let _ = std::fs::remove_dir_all(&root);
    }

    /// Runs `run_spawn` for a 400x300 window with the given hidden wait flags and returns the
    /// batch that reached `arm` and the warnings printed on the way.
    async fn arm_with_wait_flags(
        strategy: Option<&str>,
        cap_ms: Option<&str>,
    ) -> (Batch, Vec<String>) {
        arm_with_wait_flags_and_config(strategy, cap_ms, Default::default()).await
    }

    /// [`arm_with_wait_flags`] with a config file already read (`loaded`).
    async fn arm_with_wait_flags_and_config(
        strategy: Option<&str>,
        cap_ms: Option<&str>,
        loaded: spawn_at_core::settings::Loaded,
    ) -> (Batch, Vec<String>) {
        let batches = Arc::new(Mutex::new(Vec::new()));
        let backend = BatchRecorder {
            inner: OrderingMockBackend {
                calls: Arc::new(Mutex::new(Vec::new())),
            },
            batches: batches.clone(),
        };
        let args = SpawnArgs {
            geometry: crate::cli::args::GeometryArgs {
                size: Some(vec!["400".into(), "300".into()]),
                ..Default::default()
            },
            wait_strategy: strategy.map(String::from),
            wait_cap_ms: cap_ms.map(String::from),
            command: vec!["true".into()],
            ..Default::default()
        };
        crate::diagnostics::start_capturing_diagnostics();
        let res = run_spawn_with(&backend, args, false, loaded).await;
        assert!(
            res.is_ok(),
            "an override must never fail the spawn: {res:?}"
        );
        let warnings = crate::diagnostics::take_captured_diagnostics()
            .unwrap_or_default()
            .into_iter()
            .filter(|(lvl, _)| *lvl == crate::diagnostics::DiagnosticLevel::Warning)
            .map(|(_, msg)| msg)
            .collect();
        let batch = batches
            .lock()
            .unwrap()
            .first()
            .cloned()
            .expect("arm was called");
        (batch, warnings)
    }

    /// Runs `run_spawn_with` for a 400x300 window with the given focus modifiers and returns the
    /// batch that reached `arm`, plus every backend call in order.
    async fn arm_with_focus_modifiers(
        modifiers: crate::cli::SpawnFocusArgs,
    ) -> (Batch, Vec<String>) {
        let batches = Arc::new(Mutex::new(Vec::new()));
        let calls = Arc::new(Mutex::new(Vec::new()));
        let backend = BatchRecorder {
            inner: OrderingMockBackend {
                calls: calls.clone(),
            },
            batches: batches.clone(),
        };
        let args = SpawnArgs {
            geometry: crate::cli::args::GeometryArgs {
                size: Some(vec!["400".into(), "300".into()]),
                ..Default::default()
            },
            focus_modifiers: modifiers,
            command: vec!["true".into()],
            ..Default::default()
        };
        let res = run_spawn_with(&backend, args, false, Default::default()).await;
        assert!(res.is_ok(), "{res:?}");
        let mut batch = batches
            .lock()
            .unwrap()
            .first()
            .cloned()
            .expect("arm was called");
        // The entry key holds the process id and a millisecond timestamp, different every run.
        batch.entries[0].key = "<key>".into();
        let recorded = calls.lock().unwrap().clone();
        (batch, recorded)
    }

    /// The deprecated `spawn --focus`, `--no-focus` and `--defocus` (#54) stay without an effect:
    /// `run_spawn_with` builds the batch with `FocusIntent::Exclusive` whatever they say and
    /// calls no focus method on the backend. All four runs arm the same batch and make the same
    /// backend calls, so a script that still passes a flag behaves as it did. Giving a flag an
    /// effect again needs the GNOME extension to read the focus intent first.
    #[tokio::test]
    async fn test_deprecated_spawn_focus_flags_change_nothing() {
        use crate::cli::SpawnFocusArgs;
        let none = SpawnFocusArgs::default();
        let focus = SpawnFocusArgs {
            focus: true,
            ..Default::default()
        };
        let no_focus = SpawnFocusArgs {
            no_focus: true,
            ..Default::default()
        };
        let defocus = SpawnFocusArgs {
            defocus: true,
            ..Default::default()
        };

        let (base, base_calls) = arm_with_focus_modifiers(none).await;
        assert_eq!(base.focus, FocusIntent::Exclusive);
        assert_eq!(base_calls, ["prepare_claim_wait", "arm"]);

        for (name, modifiers) in [
            ("--focus", focus),
            ("--no-focus", no_focus),
            ("--defocus", defocus),
        ] {
            let (batch, calls) = arm_with_focus_modifiers(modifiers).await;
            assert_eq!(batch, base, "{name} changed the armed batch");
            assert_eq!(calls, base_calls, "{name} changed the backend calls");
        }
    }

    #[tokio::test]
    async fn test_wait_flags_reach_the_armed_entry() {
        let (batch, warnings) = arm_with_wait_flags(Some("legacy"), Some("200")).await;
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(batch.entries.len(), 1);
        let wait = batch.entries[0].wait;
        assert_eq!(
            wait.strategy,
            spawn_at_core::wait_override::WaitStrategy::Legacy
        );
        assert_eq!(wait.cap_ms, Some(200));
    }

    #[tokio::test]
    async fn test_without_wait_flags_the_entry_has_no_override() {
        // The default must stay the default end to end: no override on the entry, no warning,
        // and no "wait" key if the entry is serialised.
        let (batch, warnings) = arm_with_wait_flags(None, None).await;
        assert!(warnings.is_empty(), "{warnings:?}");
        assert!(batch.entries[0].wait.is_default());
        let json = serde_json::to_string(&batch.entries[0]).unwrap();
        assert!(!json.contains("wait"), "{json}");
        // `--wait-strategy auto` is the same as saying nothing.
        let (batch, warnings) = arm_with_wait_flags(Some("auto"), None).await;
        assert!(warnings.is_empty(), "{warnings:?}");
        assert!(batch.entries[0].wait.is_default());
    }

    #[tokio::test]
    async fn test_invalid_wait_flags_are_ignored_with_one_warning_each() {
        let (batch, warnings) = arm_with_wait_flags(Some("fast"), Some("0")).await;
        assert!(batch.entries[0].wait.is_default());
        assert_eq!(warnings.len(), 2, "{warnings:?}");
        assert!(
            warnings[0].contains("--wait-strategy 'fast'"),
            "{warnings:?}"
        );
        assert!(warnings[1].contains("--wait-cap-ms '0'"), "{warnings:?}");
        // A valid half survives an invalid other half.
        let (batch, warnings) = arm_with_wait_flags(Some("ready-wait"), Some("abc")).await;
        assert_eq!(warnings.len(), 1, "{warnings:?}");
        assert_eq!(
            batch.entries[0].wait.strategy,
            spawn_at_core::wait_override::WaitStrategy::ReadyWait
        );
        assert_eq!(batch.entries[0].wait.cap_ms, None);
    }

    fn from_file(text: &str) -> spawn_at_core::settings::Loaded {
        spawn_at_core::settings::load_text(text, "test.toml")
    }

    /// The instructions the GNOME driver would send for the entry that reached `arm`, as JSON.
    fn instruction_bytes(batch: &Batch) -> String {
        serde_json::to_string(
            &crate::platform::linux::gnome::mechanics::build_instructions_for_entry(
                &batch.entries[0],
            ),
        )
        .unwrap()
    }

    /// No config file and no flags: the arming instruction of a 400x300 spawn is the one a build
    /// without the config sent (the entry with `WaitOverride::default()`), and its wait step is
    /// exactly `{"WaitForCommit":{"timeout_ms":300}}`. An empty file, a file with only unrelated
    /// keys, and `strategy = "auto"` change nothing either.
    #[tokio::test]
    async fn test_default_spawn_instruction_bytes_are_unchanged() {
        let (plain, _) = arm_with_wait_flags(None, None).await;
        let mut reference = plain.entries[0].clone();
        reference.wait = Default::default();
        let before = serde_json::to_string(
            &crate::platform::linux::gnome::mechanics::build_instructions_for_entry(&reference),
        )
        .unwrap();
        assert_eq!(instruction_bytes(&plain), before);
        assert!(
            before.contains(r#"{"WaitForCommit":{"timeout_ms":300}}"#),
            "{before}"
        );
        for file in [
            "",
            "[update]\nchannel = \"beta\"\n",
            "[wait]\nstrategy = \"auto\"\n",
            "[spawn]\nwindow_timeout_ms = 5000\n",
        ] {
            let (b, warnings) = arm_with_wait_flags_and_config(None, None, from_file(file)).await;
            assert!(warnings.is_empty(), "{file:?}: {warnings:?}");
            assert_eq!(instruction_bytes(&b), before, "{file:?}");
        }
    }

    /// A value in the file is sent in the existing optional fields; a flag beats it; a flag of
    /// `auto` beats a file `legacy`.
    #[tokio::test]
    async fn test_config_file_values_reach_the_instruction_and_flags_win() {
        let file = "[wait]\ncap_ms = 120\nstrategy = \"legacy\"\n";
        let (b, warnings) = arm_with_wait_flags_and_config(None, None, from_file(file)).await;
        assert!(warnings.is_empty(), "{warnings:?}");
        assert!(
            instruction_bytes(&b).contains(
                r#"{"WaitForCommit":{"timeout_ms":300,"strategy":"legacy","cap_ms":120}}"#
            ),
            "{}",
            instruction_bytes(&b)
        );
        let (b, _) =
            arm_with_wait_flags_and_config(Some("ready-wait"), Some("90"), from_file(file)).await;
        assert!(
            instruction_bytes(&b).contains(
                r#"{"WaitForCommit":{"timeout_ms":300,"strategy":"ready-wait","cap_ms":90}}"#
            ),
            "{}",
            instruction_bytes(&b)
        );
        let (b, _) = arm_with_wait_flags_and_config(Some("auto"), None, from_file(file)).await;
        assert!(
            instruction_bytes(&b).contains(r#"{"WaitForCommit":{"timeout_ms":300,"cap_ms":120}}"#),
            "{}",
            instruction_bytes(&b)
        );
    }

    /// A malformed file or a bad value never fails the spawn: the warnings are printed, the rest
    /// of the file still applies, and a bad flag falls back to the file value.
    #[tokio::test]
    async fn test_bad_config_warns_and_the_spawn_goes_on() {
        let (b, warnings) =
            arm_with_wait_flags_and_config(None, None, from_file("[wait\ncap_ms = 1\n")).await;
        assert!(b.entries[0].wait.is_default());
        assert_eq!(warnings.len(), 1, "{warnings:?}");
        assert!(warnings[0].contains("line 1"), "{warnings:?}");
        let (b, warnings) = arm_with_wait_flags_and_config(
            None,
            None,
            from_file("[wait]\ncap_ms = 9999\nstrategy = \"legacy\"\nnope = 1\n"),
        )
        .await;
        assert_eq!(warnings.len(), 2, "{warnings:?}");
        assert_eq!(b.entries[0].wait.cap_ms, None);
        assert_eq!(
            b.entries[0].wait.strategy,
            spawn_at_core::wait_override::WaitStrategy::Legacy
        );
        let (b, _) =
            arm_with_wait_flags_and_config(None, Some("0"), from_file("[wait]\ncap_ms = 77\n"))
                .await;
        assert_eq!(b.entries[0].wait.cap_ms, Some(77));
    }

    struct FallbackMockBackend {
        calls: Arc<Mutex<Vec<String>>>,
    }

    #[async_trait::async_trait]
    impl Driver for FallbackMockBackend {
        async fn arm(&self, _batch: Batch) -> Result<Armed, DriverError> {
            self.calls.lock().unwrap().push("arm".into());
            Ok(Armed::default())
        }
    }

    #[async_trait::async_trait]
    impl CompositorBackend for FallbackMockBackend {
        fn name(&self) -> &'static str {
            "FallbackMock"
        }

        fn resolve_id(&self, _command: &[String], _explicit_class: Option<&str>) -> String {
            "true".into()
        }

        fn supports_claim_wait(&self) -> bool {
            false
        }

        async fn prepare_claim_wait(
            &self,
            _target_id: &str,
        ) -> Result<Option<Box<dyn ClaimSubscription>>, DriverError> {
            self.calls
                .lock()
                .unwrap()
                .push("prepare_claim_wait_fallback".into());
            Ok(None) // Extension lacks signal or driver does not support claim wait
        }

        async fn get_workareas(&self) -> Result<Vec<Rect>, DriverError> {
            Ok(vec![Rect {
                x: 0,
                y: 0,
                width: 1920,
                height: 1080,
            }])
        }

        async fn get_windows(&self) -> Result<Vec<WindowMetadata>, DriverError> {
            self.calls
                .lock()
                .unwrap()
                .push("get_windows_polling".into());
            Ok(vec![WindowMetadata {
                id: Some(202),
                pid: Some(std::process::id()),
                title: "Fallback Test".into(),
                class: "true".into(),
                app_id: Some("true".into()),
                x: 50,
                y: 50,
                w: 400,
                h: 300,
                focused: true,
                maximized: false,
                minimized: false,
                ..Default::default()
            }])
        }
    }

    #[tokio::test]
    async fn test_fallback_to_polling_when_claim_wait_unsupported() {
        let calls = Arc::new(Mutex::new(Vec::new()));
        let backend = FallbackMockBackend {
            calls: calls.clone(),
        };

        let args = SpawnArgs {
            geometry: crate::cli::args::GeometryArgs {
                size: Some(vec!["400".into(), "300".into()]),
                ..Default::default()
            },
            command: vec!["true".into()],
            ..Default::default()
        };

        let res = run_spawn_with(&backend, args, false, Default::default()).await;
        assert!(res.is_ok());

        let recorded = calls.lock().unwrap().clone();
        assert!(recorded.contains(&"prepare_claim_wait_fallback".to_string()));
        assert!(recorded.contains(&"arm".to_string()));
        assert!(recorded.contains(&"get_windows_polling".to_string()));
    }

    #[test]
    fn test_spawn_output_json_shapes() {
        // 1. Success via claim
        let success_claim = SpawnOutputJson {
            window_id: Some(101),
            x: 16,
            y: 56,
            w: 400,
            h: 300,
            rel_x: 16,
            rel_y: 16,
            area: "workarea".to_string(),
            size_raised: false,
            raised_w: false,
            raised_h: false,
            reused_existing_window: false,
            source: "claim".to_string(),
            resize: None,
        };
        let json_val: serde_json::Value = serde_json::to_value(&success_claim).unwrap();
        assert_eq!(json_val["window_id"], 101);
        assert_eq!(json_val["x"], 16);
        assert_eq!(json_val["y"], 56);
        assert_eq!(json_val["w"], 400);
        assert_eq!(json_val["h"], 300);
        assert_eq!(json_val["rel_x"], 16);
        assert_eq!(json_val["rel_y"], 16);
        assert_eq!(json_val["area"], "workarea");
        assert_eq!(json_val["size_raised"], false);
        assert_eq!(json_val["raised_w"], false);
        assert_eq!(json_val["raised_h"], false);
        assert_eq!(json_val["reused_existing_window"], false);
        assert_eq!(json_val["source"], "claim");

        // 2. Success via fallback (poll with height raised)
        let success_fallback = SpawnOutputJson {
            window_id: Some(202),
            x: 50,
            y: 50,
            w: 400,
            h: 514,
            rel_x: 50,
            rel_y: 50,
            area: "screen".to_string(),
            size_raised: true,
            raised_w: false,
            raised_h: true,
            reused_existing_window: false,
            source: "poll".to_string(),
            resize: None,
        };
        let json_val: serde_json::Value = serde_json::to_value(&success_fallback).unwrap();
        assert_eq!(json_val["window_id"], 202);
        assert_eq!(json_val["x"], 50);
        assert_eq!(json_val["y"], 50);
        assert_eq!(json_val["rel_x"], 50);
        assert_eq!(json_val["rel_y"], 50);
        assert_eq!(json_val["area"], "screen");
        assert_eq!(json_val["size_raised"], true);
        assert_eq!(json_val["raised_w"], false);
        assert_eq!(json_val["raised_h"], true);
        assert_eq!(json_val["reused_existing_window"], false);
        assert_eq!(json_val["source"], "poll");

        // 3. Reused existing window (window_id null, reused_existing_window true)
        let reused = SpawnOutputJson {
            window_id: None,
            x: 100,
            y: 150,
            w: 800,
            h: 600,
            rel_x: 100,
            rel_y: 110,
            area: "workarea".to_string(),
            size_raised: false,
            raised_w: false,
            raised_h: false,
            reused_existing_window: true,
            source: "poll".to_string(),
            resize: None,
        };
        let json_val: serde_json::Value = serde_json::to_value(&reused).unwrap();
        assert!(json_val["window_id"].is_null());
        assert_eq!(json_val["x"], 100);
        assert_eq!(json_val["y"], 150);
        assert_eq!(json_val["w"], 800);
        assert_eq!(json_val["h"], 600);
        assert_eq!(json_val["rel_x"], 100);
        assert_eq!(json_val["rel_y"], 110);
        assert_eq!(json_val["area"], "workarea");
        assert_eq!(json_val["reused_existing_window"], true);
        assert_eq!(json_val["source"], "poll");

        // 4. Timeout (window_id null, reused_existing_window false)
        let timeout = SpawnOutputJson {
            window_id: None,
            x: 0,
            y: 0,
            w: 0,
            h: 0,
            rel_x: 0,
            rel_y: -40,
            area: "workarea".to_string(),
            size_raised: false,
            raised_w: false,
            raised_h: false,
            reused_existing_window: false,
            source: "poll".to_string(),
            resize: None,
        };
        let json_val: serde_json::Value = serde_json::to_value(&timeout).unwrap();
        assert!(json_val["window_id"].is_null());
        assert_eq!(json_val["x"], 0);
        assert_eq!(json_val["y"], 0);
        assert_eq!(json_val["w"], 0);
        assert_eq!(json_val["h"], 0);
        assert_eq!(json_val["rel_x"], 0);
        assert_eq!(json_val["rel_y"], -40);
        assert_eq!(json_val["area"], "workarea");
        assert_eq!(json_val["reused_existing_window"], false);
        assert_eq!(json_val["source"], "poll");
    }

    fn sample_output(
        resize: Option<spawn_at_core::resize_report::ResizeReport>,
    ) -> SpawnOutputJson {
        SpawnOutputJson {
            window_id: Some(7),
            x: 1104,
            y: 464,
            w: 494,
            h: 292,
            rel_x: 1104,
            rel_y: 424,
            area: "workarea".to_string(),
            size_raised: false,
            raised_w: false,
            raised_h: false,
            reused_existing_window: false,
            source: "claim".to_string(),
            resize,
        }
    }

    /// With a protocol 6 outcome the JSON has a `resize` object with the keys outcome, requested,
    /// final, waited_ms and reason, and every pre-existing key keeps its value.
    #[test]
    fn test_spawn_output_json_resize_object() {
        let report = spawn_at_core::resize_report::ResizeReport::from_wire(
            "adjusted", 494, 292, 41, "quiet",
        )
        .with_requested(500, 300);
        let value = serde_json::to_value(sample_output(Some(report))).unwrap();
        assert_eq!(
            value["resize"],
            serde_json::json!({
                "outcome": "adjusted",
                "requested": {"w": 500, "h": 300},
                "final": {"w": 494, "h": 292},
                "waited_ms": 41,
                "reason": "quiet"
            })
        );
        assert_eq!(value["window_id"], 7);
        assert_eq!(value["source"], "claim");
    }

    /// Without an outcome (protocol 5, legacy-strategy window, poll fallback) the key is absent,
    /// so the output is exactly what it was before protocol 6.
    #[test]
    fn test_spawn_output_json_without_resize_has_no_resize_key() {
        let value = serde_json::to_value(sample_output(None)).unwrap();
        assert!(value.as_object().unwrap().get("resize").is_none());
        let mut keys: Vec<_> = value.as_object().unwrap().keys().cloned().collect();
        keys.sort();
        assert_eq!(
            keys,
            [
                "area",
                "h",
                "raised_h",
                "raised_w",
                "rel_x",
                "rel_y",
                "reused_existing_window",
                "size_raised",
                "source",
                "w",
                "window_id",
                "x",
                "y"
            ]
        );
    }

    /// A consumer reading output from an older CLI (no `resize` key) still parses it.
    #[test]
    fn test_spawn_output_json_from_older_cli_parses() {
        let old = r#"{"window_id":7,"x":1,"y":2,"w":3,"h":4,"rel_x":1,"rel_y":2,"area":"workarea",
            "size_raised":false,"reused_existing_window":false,"source":"claim"}"#;
        let parsed: SpawnOutputJson = serde_json::from_str(old).unwrap();
        assert!(parsed.resize.is_none());
    }

    #[test]
    fn test_capturing_stdout_returns_without_waiting_for_child() {
        let mut child_cmd = std::process::Command::new("sh");
        child_cmd.args(["-c", "sleep 5"]);
        configure_child_process(&mut child_cmd, true);

        let start = std::time::Instant::now();
        let mut child = child_cmd.spawn().expect("failed to spawn child");

        // The process was detached and stdio redirected to null;
        // spawn returns immediately and child does not hold any inherited pipe.
        assert!(start.elapsed() < std::time::Duration::from_millis(500));
        let _ = child.kill();
        let _ = child.wait();
    }

    #[test]
    fn test_child_in_different_session_or_process_group() {
        let mut child_cmd = std::process::Command::new("sleep");
        child_cmd.arg("10");
        configure_child_process(&mut child_cmd, true);

        let mut child = child_cmd.spawn().expect("failed to spawn sleep");
        let child_pid = child.id() as i32;

        unsafe {
            let parent_sid = libc::getsid(0);
            let child_sid = libc::getsid(child_pid);
            let parent_pgid = libc::getpgrp();
            let child_pgid = libc::getpgid(child_pid);

            assert!(
                child_sid != parent_sid || child_pgid != parent_pgid,
                "Child was not placed in its own session or process group!"
            );
        }

        let _ = child.kill();
        let _ = child.wait();
    }

    #[test]
    fn test_sigint_to_parent_process_group_does_not_reach_child() {
        let mut child_cmd = std::process::Command::new("sleep");
        child_cmd.arg("10");
        configure_child_process(&mut child_cmd, true);

        let mut child = child_cmd.spawn().expect("failed to spawn child");
        let child_pid = child.id() as i32;

        unsafe {
            let child_pgid = libc::getpgid(child_pid);
            let current_pgid = libc::getpgrp();
            assert_ne!(
                child_pgid, current_pgid,
                "Child should have its own process group distinct from parent"
            );

            // Child is alive
            assert_eq!(libc::kill(child_pid, 0), 0);
        }

        let _ = child.kill();
        let _ = child.wait();
    }

    /// What a `WithdrawMock` shows for the wait after `arm`.
    #[derive(Clone, Copy, PartialEq)]
    enum Wait {
        /// No claim support and no window ever listed: the poll times out.
        NoWindow,
        /// Claim support; the claim signal never comes (`wait_claim` errors after its timeout),
        /// then the poll times out.
        ClaimTimesOut,
        /// As `ClaimTimesOut`, with one window of the app listed from the start: a single-instance
        /// app whose window is already open.
        ClaimTimesOutOldWindow,
        /// Claim support and a claim arrives at once.
        Claimed,
        /// No claim support; the first `get_windows` is empty and later ones list a new window.
        PollFindsNewWindow,
        /// No claim support; one window of the app is listed from the start and stays.
        ReusesOldWindow,
    }

    const WITHDRAW_TOKEN: &str = "withdraw-test-app";

    struct WithdrawClaimSub {
        claims: bool,
    }

    #[async_trait::async_trait]
    impl ClaimSubscription for WithdrawClaimSub {
        async fn wait_claim(&mut self, timeout: Duration) -> Result<ClaimResult, DriverError> {
            if self.claims {
                return TestClaimSub.wait_claim(timeout).await;
            }
            tokio::time::sleep(timeout).await;
            Err(DriverError::TargetNotFound("no claim signal".into()))
        }
    }

    /// Records the `disarm_entry` calls as `"<token>|<entry_key>"`.
    struct WithdrawMock {
        wait: Wait,
        arm_fails: bool,
        get_windows_calls: Arc<Mutex<u32>>,
        disarmed: Arc<Mutex<Vec<String>>>,
        /// What `opens_one_window` answers.
        one_window: bool,
    }

    impl WithdrawMock {
        fn new(wait: Wait) -> Self {
            Self {
                wait,
                arm_fails: false,
                one_window: true,
                get_windows_calls: Arc::new(Mutex::new(0)),
                disarmed: Arc::new(Mutex::new(Vec::new())),
            }
        }
    }

    #[async_trait::async_trait]
    impl Driver for WithdrawMock {
        async fn arm(&self, _batch: Batch) -> Result<Armed, DriverError> {
            if self.arm_fails {
                return Err(DriverError::IpcError("no extension".into()));
            }
            Ok(Armed {
                launch_env: Vec::new(),
                token: Some(WITHDRAW_TOKEN.into()),
            })
        }

        async fn disarm_entry(&self, token: &str, entry_key: &str) -> Result<bool, DriverError> {
            self.disarmed
                .lock()
                .unwrap()
                .push(format!("{token}|{entry_key}"));
            Ok(true)
        }
    }

    #[async_trait::async_trait]
    impl CompositorBackend for WithdrawMock {
        fn name(&self) -> &'static str {
            "WithdrawMock"
        }

        fn resolve_id(&self, _command: &[String], _explicit_class: Option<&str>) -> String {
            WITHDRAW_TOKEN.into()
        }

        fn opens_one_window(&self, _app_id: &str) -> bool {
            self.one_window
        }

        async fn prepare_claim_wait(
            &self,
            _target_id: &str,
        ) -> Result<Option<Box<dyn ClaimSubscription>>, DriverError> {
            Ok(match self.wait {
                Wait::Claimed => Some(Box::new(WithdrawClaimSub { claims: true })),
                Wait::ClaimTimesOut | Wait::ClaimTimesOutOldWindow => {
                    Some(Box::new(WithdrawClaimSub { claims: false }))
                }
                _ => None,
            })
        }

        async fn get_workareas(&self) -> Result<Vec<Rect>, DriverError> {
            Ok(vec![Rect {
                x: 0,
                y: 0,
                width: 1920,
                height: 1080,
            }])
        }

        async fn get_windows(&self) -> Result<Vec<WindowMetadata>, DriverError> {
            let mut n = self.get_windows_calls.lock().unwrap();
            *n += 1;
            let listed = match self.wait {
                Wait::NoWindow | Wait::ClaimTimesOut => false,
                Wait::Claimed => true,
                Wait::PollFindsNewWindow => *n > 1,
                Wait::ReusesOldWindow | Wait::ClaimTimesOutOldWindow => true,
            };
            if !listed {
                return Ok(Vec::new());
            }
            Ok(vec![WindowMetadata {
                id: Some(if self.wait == Wait::PollFindsNewWindow {
                    900
                } else {
                    7
                }),
                pid: None,
                title: "Test".into(),
                class: WITHDRAW_TOKEN.into(),
                app_id: Some(WITHDRAW_TOKEN.into()),
                x: 10,
                y: 10,
                w: 400,
                h: 300,
                ..Default::default()
            }])
        }
    }

    /// Runs `spawn -- true` against `backend` with a 50 ms window wait and returns the
    /// `disarm_entry` calls.
    async fn disarmed_by_spawn(backend: WithdrawMock, no_wait: bool) -> Vec<String> {
        let args = SpawnArgs {
            geometry: crate::cli::args::GeometryArgs {
                size: Some(vec!["400".into(), "300".into()]),
                ..Default::default()
            },
            command: vec!["true".into()],
            ..Default::default()
        };
        let loaded = spawn_at_core::settings::Loaded {
            settings: spawn_at_core::settings::Settings {
                window_timeout_ms: Some(50),
                ..Default::default()
            },
            warnings: Vec::new(),
        };
        let res = run_spawn_with(&backend, args, no_wait, loaded).await;
        assert!(res.is_ok(), "{res:?}");
        let calls = backend.disarmed.lock().unwrap().clone();
        calls
    }

    /// The entry key is `spawn-at-<pid>-<ms>_TIME0`; the test can not know the time, so it
    /// checks the part it can.
    fn assert_withdrew_own_entry(calls: &[String]) {
        assert_eq!(calls.len(), 1, "exactly one disarm_entry call: {calls:?}");
        let prefix = format!("{WITHDRAW_TOKEN}|spawn-at-{}-", std::process::id());
        assert!(calls[0].starts_with(&prefix), "{calls:?} vs {prefix}");
    }

    #[tokio::test]
    async fn test_a_timeout_withdraws_the_entry_it_armed() {
        let calls = disarmed_by_spawn(WithdrawMock::new(Wait::NoWindow), false).await;
        assert_withdrew_own_entry(&calls);
    }

    #[tokio::test]
    async fn test_a_claim_signal_that_never_comes_then_a_poll_timeout_withdraws_the_entry() {
        let calls = disarmed_by_spawn(WithdrawMock::new(Wait::ClaimTimesOut), false).await;
        assert_withdrew_own_entry(&calls);
    }

    #[tokio::test]
    async fn test_an_app_that_reused_an_old_window_withdraws_the_entry() {
        let calls = disarmed_by_spawn(WithdrawMock::new(Wait::ReusesOldWindow), false).await;
        assert_withdrew_own_entry(&calls);
    }

    #[tokio::test]
    async fn test_a_window_found_by_polling_without_a_claim_withdraws_the_entry() {
        let calls = disarmed_by_spawn(WithdrawMock::new(Wait::PollFindsNewWindow), false).await;
        assert_withdrew_own_entry(&calls);
    }

    #[tokio::test]
    async fn test_a_claimed_window_does_not_withdraw_anything() {
        let calls = disarmed_by_spawn(WithdrawMock::new(Wait::Claimed), false).await;
        assert!(calls.is_empty(), "{calls:?}");
    }

    #[tokio::test]
    async fn test_no_wait_and_a_failed_arm_withdraw_nothing() {
        let calls = disarmed_by_spawn(WithdrawMock::new(Wait::NoWindow), true).await;
        assert!(
            calls.is_empty(),
            "--no-wait never waits, so never gives up: {calls:?}"
        );

        let mut failing = WithdrawMock::new(Wait::NoWindow);
        failing.arm_fails = true;
        let calls = disarmed_by_spawn(failing, false).await;
        assert!(calls.is_empty(), "nothing was armed: {calls:?}");
    }

    /// Runs `spawn -- <command>` with a 1500 ms window wait, checks that the entry was withdrawn,
    /// and returns how long the run took.
    async fn spawn_took(backend: WithdrawMock, command: &[&str]) -> Duration {
        let args = SpawnArgs {
            command: command.iter().map(|s| s.to_string()).collect(),
            ..Default::default()
        };
        let loaded = spawn_at_core::settings::Loaded {
            settings: spawn_at_core::settings::Settings {
                window_timeout_ms: Some(1500),
                ..Default::default()
            },
            warnings: Vec::new(),
        };
        let started = std::time::Instant::now();
        let res = run_spawn_with(&backend, args, false, loaded).await;
        let took = started.elapsed();
        assert!(res.is_ok(), "{res:?}");
        assert_withdrew_own_entry(&backend.disarmed.lock().unwrap());
        took
    }

    /// A single-window app that exits at once with status 0 while its window is open (a popup run
    /// again): the claim wait is followed by a 200 ms poll, not a second 1500 ms one. The bound of
    /// 2500 ms leaves 800 ms of slack; two full waits take at least 3000 ms (#92).
    #[tokio::test]
    async fn test_a_handover_to_an_open_window_waits_only_once() {
        let took = spawn_took(WithdrawMock::new(Wait::ClaimTimesOutOldWindow), &["true"]).await;
        assert!(took < Duration::from_millis(2500), "{took:?}");
    }

    /// Both full waits stay when a window may still come: the program is still running, it failed,
    /// no window of the app was open, or the app does not declare a single window (`code folder`
    /// exits at once and opens its window later).
    #[tokio::test]
    async fn test_both_waits_stay_when_a_window_may_still_come() {
        for (wait, command, one_window) in [
            (Wait::ClaimTimesOutOldWindow, &["sleep", "4"][..], true),
            (Wait::ClaimTimesOutOldWindow, &["false"][..], true),
            (Wait::ClaimTimesOut, &["true"][..], true),
            (Wait::ClaimTimesOutOldWindow, &["true"][..], false),
        ] {
            let mut backend = WithdrawMock::new(wait);
            backend.one_window = one_window;
            let took = spawn_took(backend, command).await;
            assert!(
                took >= Duration::from_millis(3000),
                "{command:?} {one_window}: {took:?}"
            );
        }
    }

    /// The part after `_TIME` in a launch key, as GDK reads it: `strtoul` on the text after the
    /// last `_TIME`.
    fn time_part(key: &str) -> &str {
        key.rsplit_once("_TIME").expect("a _TIME part").1
    }

    #[test]
    fn test_launch_key_has_the_documented_shape() {
        let key = launch_key();
        let rest = key.strip_prefix("spawn-at-").expect("spawn-at- prefix");
        let (pid, rest) = rest.split_once('-').expect("spawn-at-<pid>-...");
        let (ms, time) = rest.split_once("_TIME").expect("..._TIME<n>");
        assert_eq!(pid, std::process::id().to_string(), "{key}");
        assert!(
            ms.len() >= 13 && ms.chars().all(|c| c.is_ascii_digit()),
            "13 or more digits of milliseconds since the epoch: {key}"
        );
        assert_eq!(time, "0", "{key}");
        assert!(
            key.is_ascii() && !key.contains(char::is_whitespace),
            "{key}"
        );
    }

    /// A 13-digit millisecond epoch cut to 32 bits is weeks ahead of Mutter's clock, and that was
    /// the crash. The part after `_TIME` must be a value a 32-bit X timestamp can hold, and must
    /// not be the epoch value (with or without wrapping to 32 bits).
    #[test]
    fn test_launch_key_time_part_is_a_valid_u32_and_not_an_epoch_ms() {
        let key = launch_key();
        let time: u32 = time_part(&key)
            .parse()
            .expect("the time part parses as a u32");
        let ms: u64 = key
            .rsplit_once('-')
            .and_then(|(_, tail)| tail.split_once("_TIME"))
            .map(|(ms, _)| ms.parse().expect("ms"))
            .expect("ms field");
        assert_ne!(u64::from(time), ms, "{key}");
        assert_ne!(time, ms as u32, "the epoch value cut to 32 bits: {key}");
        assert_eq!(
            time, 0,
            "CurrentTime: no timestamp, can not be ahead of any clock"
        );
    }

    #[test]
    fn test_launch_keys_differ_by_pid_and_by_millisecond() {
        let a = format_launch_key(100, 1_793_000_000_000);
        assert_eq!(a, "spawn-at-100-1793000000000_TIME0");
        assert_ne!(
            a,
            format_launch_key(101, 1_793_000_000_000),
            "another process"
        );
        assert_ne!(
            a,
            format_launch_key(100, 1_793_000_000_001),
            "another millisecond"
        );
    }

    #[test]
    fn test_launch_keys_are_unique_across_calls_and_threads() {
        // 8 threads x 200 calls inside what is usually one or two milliseconds.
        let handles: Vec<_> = (0..8)
            .map(|_| std::thread::spawn(|| (0..200).map(|_| launch_key()).collect::<Vec<_>>()))
            .collect();
        let all: Vec<String> = handles
            .into_iter()
            .flat_map(|h| h.join().expect("thread"))
            .collect();
        let unique: std::collections::HashSet<&String> = all.iter().collect();
        assert_eq!(unique.len(), all.len(), "a key was handed out twice");
    }

    #[test]
    fn test_next_key_ms_never_repeats_when_the_clock_stands_still() {
        let last = AtomicU64::new(0);
        let first = next_key_ms(&last, 1_793_000_000_000);
        let second = next_key_ms(&last, 5);
        let third = next_key_ms(&last, 1_793_000_000_000);
        assert!(second > first && third > second, "{first} {second} {third}");
    }

    /// Runs `spawn` against a backend whose `arm` is the real X11 driver's (it only builds the
    /// environment), with a child that writes its environment to a file. The child must get exactly
    /// the two startup variables, both holding the key of the batch entry, and nothing else of that
    /// family.
    #[cfg(target_os = "linux")]
    #[tokio::test]
    async fn test_the_child_environment_has_exactly_the_two_startup_variables() {
        struct RealArm(BatchRecorder);

        #[async_trait::async_trait]
        impl Driver for RealArm {
            async fn arm(&self, batch: Batch) -> Result<Armed, DriverError> {
                self.0.batches.lock().unwrap().push(batch.clone());
                crate::platform::linux::x11::X11Driver.arm(batch).await
            }
        }

        #[async_trait::async_trait]
        impl CompositorBackend for RealArm {
            fn name(&self) -> &'static str {
                "RealArm"
            }
            fn resolve_id(&self, command: &[String], explicit_class: Option<&str>) -> String {
                self.0.resolve_id(command, explicit_class)
            }
        }

        let dir = std::env::temp_dir().join(format!("spawn-at-key-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("temp dir");
        let out = dir.join("env.txt");
        let batches = Arc::new(Mutex::new(Vec::new()));
        let backend = RealArm(BatchRecorder {
            inner: OrderingMockBackend {
                calls: Arc::new(Mutex::new(Vec::new())),
            },
            batches: batches.clone(),
        });
        let args = SpawnArgs {
            command: vec![
                "sh".into(),
                "-c".into(),
                format!("env > '{}'", out.display()),
            ],
            ..Default::default()
        };
        let loaded = spawn_at_core::settings::Loaded {
            settings: spawn_at_core::settings::Settings {
                window_timeout_ms: Some(50),
                ..Default::default()
            },
            warnings: Vec::new(),
        };
        run_spawn_with(&backend, args, true, loaded)
            .await
            .expect("spawn");

        let key = batches.lock().unwrap()[0].entries[0].key.clone();
        let mut text = String::new();
        for _ in 0..100 {
            text = std::fs::read_to_string(&out).unwrap_or_default();
            if text.contains("PATH=") {
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        let _ = std::fs::remove_dir_all(&dir);
        let startup: Vec<&str> = text
            .lines()
            .filter(|l| {
                l.starts_with("DESKTOP_STARTUP_ID=") || l.starts_with("XDG_ACTIVATION_TOKEN=")
            })
            .collect();
        let mut expected = vec![
            format!("DESKTOP_STARTUP_ID={key}"),
            format!("XDG_ACTIVATION_TOKEN={key}"),
        ];
        let mut got: Vec<String> = startup.iter().map(|s| s.to_string()).collect();
        expected.sort();
        got.sort();
        assert_eq!(got, expected, "child environment:\n{text}");
        assert_eq!(time_part(&key), "0", "{key}");
    }
}
