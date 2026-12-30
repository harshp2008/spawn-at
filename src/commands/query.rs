//! The handler of `spawn-at query` (`layout`, `pointer`, `windows`) and the function that fills in
//! each window's position relative to its monitor.
//!
//! It only reads: every call goes to a `CompositorBackend` getter and the result is printed to
//! stdout (plain table, or JSON with `--json`). It must not change window or compositor state.

use crate::cli::QueryCommands;
use crate::platform::capability::{HelperNeed, HelperStatus};
use crate::platform::CompositorBackend;
use crate::target::{RelPosition, WindowMetadata};
use spawn_at_core::geometry::{Area, LayoutRect, MonitorLayout, Rect};

/// Runs one `spawn-at query` subcommand and prints its result to stdout.
///
/// - `layout`: one table row per monitor (index, name, primary, scale, screen and work area as
///   `WxH@X,Y`, insets top/right/bottom/left), then the layout's note if it has one; `-` marks a
///   missing value. With `json` the serialized layout is printed instead.
/// - `pointer`: `x, y` of the cursor. There is no JSON form.
/// - `windows`: one row per window, or a JSON array with `json`. Relative coordinates are
///   computed for `area` (see [`compute_relative_window_coordinates`]). If
///   `helper_status(MonitorAndState)` says the extension helper is outdated, its message is
///   printed with `render_info` and the `monitor` and `state` of every window are dropped.
///
/// Errors: any failing backend call (`get_layout` for `layout`, `get_cursor_position` for
/// `pointer`, `get_windows` for `windows`) and JSON serialization. For `windows`, a failing
/// `get_layout` is not an error: the monitor and work area lists are tried instead, and if those
/// fail too, no window gets relative coordinates.
pub async fn run_query(
    backend: &dyn CompositorBackend,
    cmd: QueryCommands,
) -> Result<(), Box<dyn std::error::Error>> {
    match cmd {
        QueryCommands::Layout { json } => {
            let layout = backend.get_layout().await?;
            if json {
                println!("{}", serde_json::to_string(&layout)?);
            } else {
                println!(
                    "{:<3}  {:<12}  {:<7}  {:<5}  {:<17}  {:<17}  INSETS (T/R/B/L)",
                    "MON", "NAME", "PRIMARY", "SCALE", "SCREEN", "WORKAREA"
                );
                for m in &layout.monitors {
                    let mon_str = format!("{}", m.index);
                    let name_str = m.name.as_deref().unwrap_or("-");
                    let primary_str = if m.primary { "yes" } else { "no" };
                    let scale_str = m
                        .scale
                        .map(|s| format!("{}", s))
                        .unwrap_or_else(|| "-".to_string());
                    let screen_str = m
                        .screen
                        .map(|s| format!("{}x{}@{},{}", s.w, s.h, s.x, s.y))
                        .unwrap_or_else(|| "-".to_string());
                    let workarea_str = m
                        .workarea
                        .map(|w| format!("{}x{}@{},{}", w.w, w.h, w.x, w.y))
                        .unwrap_or_else(|| "-".to_string());
                    let insets_str = m
                        .insets
                        .map(|ins| format!("{}/{}/{}/{}", ins.top, ins.right, ins.bottom, ins.left))
                        .unwrap_or_else(|| "-".to_string());
                    println!(
                        "{:<3}  {:<12}  {:<7}  {:<5}  {:<17}  {:<17}  {}",
                        mon_str,
                        name_str,
                        primary_str,
                        scale_str,
                        screen_str,
                        workarea_str,
                        insets_str
                    );
                }
                if let Some(ref note) = layout.note {
                    println!("\nNote: {}", note);
                }
            }
        }
        QueryCommands::Pointer => {
            let (x, y) = backend.get_cursor_position().await?;
            println!("{}, {}", x, y);
        }
        QueryCommands::Windows { json, area } => {
            let need = HelperNeed::MonitorAndState;
            let status = backend.helper_status(need).await;
            let is_older = match status {
                HelperStatus::Outdated { found, .. } => Some(found),
                HelperStatus::Ok => None,
            };
            if let Some(message) = status.message(need) {
                crate::diagnostics::render_info(&message);
            }
            let mut windows = backend.get_windows().await?;
            if is_older.is_some() {
                for w in &mut windows {
                    w.monitor = None;
                    w.state = None;
                }
            }

            // The monitor and work area lists are fetched only when `get_layout` failed; with a
            // layout they stay `None`.
            let layout_opt = backend.get_layout().await.ok();
            let workareas_fallback = if layout_opt.is_none() {
                backend.get_workareas().await.ok()
            } else {
                None
            };
            let monitors_fallback = if layout_opt.is_none() {
                backend.get_monitors().await.ok()
            } else {
                None
            };

            compute_relative_window_coordinates(
                &mut windows,
                layout_opt.as_ref(),
                workareas_fallback.as_deref(),
                monitors_fallback.as_deref(),
                area,
            );

            if json {
                println!("{}", serde_json::to_string(&windows)?);
            } else {
                // Column widths are the longest cell, with minimums of 2 (ID), 3 (PID, MON), 5
                // (CLASS, STATE), 8 (GEOMETRY) and 3 (REL); FOCUSED is fixed at 7. CLASS and STATE
                // are measured in bytes, so a non-ASCII class makes its column wider than the text.
                let id_w = windows
                    .iter()
                    .map(|w| w.id.map(|i| i.to_string().len()).unwrap_or(1))
                    .max()
                    .unwrap_or(2)
                    .max(2);
                let pid_w = windows
                    .iter()
                    .map(|w| w.pid.map(|p| p.to_string().len()).unwrap_or(1))
                    .max()
                    .unwrap_or(3)
                    .max(3);
                let class_w = windows
                    .iter()
                    .map(|w| w.class.len())
                    .max()
                    .unwrap_or(5)
                    .max(5);
                let mon_w = windows
                    .iter()
                    .map(|w| w.monitor.map(|m| m.to_string().len()).unwrap_or(1))
                    .max()
                    .unwrap_or(3)
                    .max(3);
                let state_w = windows
                    .iter()
                    .map(|w| w.state.as_deref().unwrap_or("-").len())
                    .max()
                    .unwrap_or(5)
                    .max(5);
                let geom_w = windows
                    .iter()
                    .map(|w| format!("{}x{}@{},{}", w.w, w.h, w.x, w.y).len())
                    .max()
                    .unwrap_or(8)
                    .max(8);
                let rel_w = windows
                    .iter()
                    .map(|w| {
                        if let Some(ref r) = w.rel {
                            format!("{},{}", r.x, r.y).len()
                        } else {
                            1
                        }
                    })
                    .max()
                    .unwrap_or(3)
                    .max(3);
                let focused_w = 7;

                println!(
                    "{:<id_w$}  {:<pid_w$}  {:<class_w$}  {:<mon_w$}  {:<state_w$}  {:<geom_w$}  {:<rel_w$}  {:<focused_w$}  TITLE",
                    "ID", "PID", "CLASS", "MON", "STATE", "GEOMETRY", "REL", "FOCUSED"
                );
                for w in &windows {
                    let id_str =
                        w.id.map(|id| id.to_string())
                            .unwrap_or_else(|| "-".to_string());
                    let pid_str = w
                        .pid
                        .map(|pid| pid.to_string())
                        .unwrap_or_else(|| "-".to_string());
                    let mon_str = w
                        .monitor
                        .map(|m| m.to_string())
                        .unwrap_or_else(|| "-".to_string());
                    let state_str = w.state.clone().unwrap_or_else(|| "-".to_string());
                    let geom_str = format!("{}x{}@{},{}", w.w, w.h, w.x, w.y);
                    let rel_str = if let Some(ref r) = w.rel {
                        format!("{},{}", r.x, r.y)
                    } else {
                        "-".to_string()
                    };
                    let focused_str = if w.focused { "*" } else { "" };
                    println!(
                        "{:<id_w$}  {:<pid_w$}  {:<class_w$}  {:<mon_w$}  {:<state_w$}  {:<geom_w$}  {:<rel_w$}  {:<focused_w$}  {}",
                        id_str, pid_str, w.class, mon_str, state_str, geom_str, rel_str, focused_str, w.title
                    );
                }
            }
        }
    }
    Ok(())
}

/// Sets `rel` and `area` on every window: its position relative to the top-left corner of the
/// chosen area of its own monitor, in the same units as `x` and `y` (px).
///
/// - `Unbounded`: `rel` is the window's `x`, `y` and `area` is `"unbounded"`.
/// - `Screen` / `Workarea`: the monitor is looked up by the window's `monitor` index, in
///   `layout_opt` if given, else in `monitors_fallback` / `workareas_fallback` by list position.
///   `area` is then `"screen"` or `"workarea"`. A window with no `monitor`, or whose monitor is
///   not found, gets `rel = None` and `area = None`.
///
/// Does not fail and does not clamp: a window partly off its monitor gets negative `rel`.
pub fn compute_relative_window_coordinates(
    windows: &mut [WindowMetadata],
    layout_opt: Option<&MonitorLayout>,
    workareas_fallback: Option<&[Rect]>,
    monitors_fallback: Option<&[Rect]>,
    area: Area,
) {
    for w in windows {
        match area {
            Area::Unbounded => {
                w.rel = Some(RelPosition { x: w.x, y: w.y });
                w.area = Some("unbounded".to_string());
            }
            Area::Screen => {
                if let Some(mon_idx) = w.monitor {
                    let screen_rect = if let Some(layout) = layout_opt {
                        layout
                            .monitors
                            .iter()
                            .find(|m| m.index as i32 == mon_idx)
                            .and_then(|m| m.screen)
                    } else if let Some(mons) = monitors_fallback {
                        if (mon_idx as usize) < mons.len() {
                            Some(LayoutRect::from(mons[mon_idx as usize]))
                        } else {
                            None
                        }
                    } else {
                        None
                    };

                    if let Some(s) = screen_rect {
                        w.rel = Some(RelPosition {
                            x: w.x - s.x,
                            y: w.y - s.y,
                        });
                        w.area = Some("screen".to_string());
                    } else {
                        w.rel = None;
                        w.area = None;
                    }
                } else {
                    w.rel = None;
                    w.area = None;
                }
            }
            Area::Workarea => {
                if let Some(mon_idx) = w.monitor {
                    let workarea_rect = if let Some(layout) = layout_opt {
                        layout
                            .monitors
                            .iter()
                            .find(|m| m.index as i32 == mon_idx)
                            .and_then(|m| m.workarea)
                    } else if let Some(was) = workareas_fallback {
                        if (mon_idx as usize) < was.len() {
                            Some(LayoutRect::from(was[mon_idx as usize]))
                        } else {
                            None
                        }
                    } else {
                        None
                    };

                    if let Some(wa) = workarea_rect {
                        w.rel = Some(RelPosition {
                            x: w.x - wa.x,
                            y: w.y - wa.y,
                        });
                        w.area = Some("workarea".to_string());
                    } else {
                        w.rel = None;
                        w.area = None;
                    }
                } else {
                    w.rel = None;
                    w.area = None;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
