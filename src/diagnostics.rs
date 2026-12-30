//! # Centralized Diagnostics Layer
//!
//! Provides typed diagnostic messages and a unified reporting pipeline for both
//! `spawn` and `transform` commands across all platforms.

use spawn_at_core::geometry::{calculate_rect_from_placement, Area, PlacementParams, Rect};
use std::io::IsTerminal;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiagnosticLevel {
    Info,
    Warning,
    Error,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColorCapability {
    Disabled,
    Basic,
    Color256,
    TrueColor,
}

/// Detects terminal color capabilities with support for truecolor, 256color, ANSI fallback,
/// NO_COLOR, TERM=dumb, and TTY checks.
pub fn detect_color_capability_for_stream(is_terminal: bool) -> ColorCapability {
    if !is_terminal {
        return ColorCapability::Disabled;
    }
    if std::env::var_os("NO_COLOR").is_some_and(|v| !v.is_empty()) {
        return ColorCapability::Disabled;
    }
    if std::env::var("TERM").is_ok_and(|t| t == "dumb") {
        return ColorCapability::Disabled;
    }
    if std::env::var("COLORTERM").is_ok_and(|ct| ct == "truecolor" || ct == "24bit") {
        return ColorCapability::TrueColor;
    }
    if std::env::var("TERM").is_ok_and(|t| t.contains("256color")) {
        return ColorCapability::Color256;
    }
    ColorCapability::Basic
}

/// Serialises the tests that change NO_COLOR or TERM (the environment is shared by all test threads).
#[cfg(test)]
pub static ENV_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Detects color capability on stderr.
pub fn detect_color_capability() -> ColorCapability {
    detect_color_capability_for_stream(std::io::stderr().is_terminal())
}

/// Formats the diagnostic prefix label according to the color capability.
pub fn format_label(level: DiagnosticLevel, cap: ColorCapability) -> String {
    match cap {
        ColorCapability::Disabled => match level {
            DiagnosticLevel::Info => "[spawn-at] INFO:".to_string(),
            DiagnosticLevel::Warning => "[spawn-at] WARNING:".to_string(),
            DiagnosticLevel::Error => "[spawn-at] ERROR:".to_string(),
        },
        ColorCapability::Basic => match level {
            DiagnosticLevel::Info => "\x1b[1;34m[spawn-at] INFO:\x1b[0m".to_string(),
            DiagnosticLevel::Warning => "\x1b[1;33m[spawn-at] WARNING:\x1b[0m".to_string(),
            DiagnosticLevel::Error => "\x1b[1;31m[spawn-at] ERROR:\x1b[0m".to_string(),
        },
        ColorCapability::Color256 => match level {
            DiagnosticLevel::Info => "\x1b[1;34m[spawn-at] INFO:\x1b[0m".to_string(),
            DiagnosticLevel::Warning => "\x1b[1;38;5;208m[spawn-at] WARNING:\x1b[0m".to_string(),
            DiagnosticLevel::Error => "\x1b[1;31m[spawn-at] ERROR:\x1b[0m".to_string(),
        },
        ColorCapability::TrueColor => match level {
            DiagnosticLevel::Info => "\x1b[1;34m[spawn-at] INFO:\x1b[0m".to_string(),
            DiagnosticLevel::Warning => {
                "\x1b[1;38;2;255;140;0m[spawn-at] WARNING:\x1b[0m".to_string()
            }
            DiagnosticLevel::Error => "\x1b[1;31m[spawn-at] ERROR:\x1b[0m".to_string(),
        },
    }
}

/// Formats a complete labeled message given a level, message body, and color capability.
pub fn format_message_with_capability(
    level: DiagnosticLevel,
    msg: &str,
    cap: ColorCapability,
) -> String {
    format!("{} {}", format_label(level, cap), msg)
}

thread_local! {
    static DIAGNOSTIC_SINK: std::cell::RefCell<Option<Vec<(DiagnosticLevel, String)>>> =
        const { std::cell::RefCell::new(None) };
}

#[cfg(test)]
pub fn start_capturing_diagnostics() {
    DIAGNOSTIC_SINK.with(|sink| {
        *sink.borrow_mut() = Some(Vec::new());
    });
}

#[cfg(test)]
pub fn take_captured_diagnostics() -> Option<Vec<(DiagnosticLevel, String)>> {
    DIAGNOSTIC_SINK.with(|sink| sink.borrow_mut().take())
}

/// Renders a diagnostic message directly to stderr with color detection.
pub fn render_diagnostic_message(level: DiagnosticLevel, msg: &str) {
    let captured = DIAGNOSTIC_SINK.with(|sink| {
        if let Some(ref mut vec) = *sink.borrow_mut() {
            vec.push((level, msg.to_string()));
            true
        } else {
            false
        }
    });
    if captured {
        return;
    }
    eprintln!(
        "{}",
        format_message_with_capability(level, msg, detect_color_capability())
    );
}

/// Centralized renderer for user-facing INFO diagnostics.
pub fn render_info(msg: &str) {
    render_diagnostic_message(DiagnosticLevel::Info, msg);
}

/// Centralized renderer for user-facing WARNING diagnostics.
pub fn render_warning(msg: &str) {
    render_diagnostic_message(DiagnosticLevel::Warning, msg);
}

/// Centralized renderer for user-facing ERROR diagnostics.
pub fn render_error(msg: &str) {
    render_diagnostic_message(DiagnosticLevel::Error, msg);
}

/// Centralized renderer for debug messages.
pub fn render_debug(msg: &str) {
    eprintln!("[spawn-at] DEBUG: {}", msg);
}

/// The position part of a request, in the words of the success message: `reference` is the
/// text for what was given (`offset (100, 100)`, `anchor top-left, offset (8, 8)`), and `area`
/// and `origin` say which rectangle it is measured from. `origin` is the top-left of the
/// params' `workarea` rectangle; it is not shown for [`Area::Unbounded`], where the origin is
/// the global (0, 0).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RequestedPlacement {
    reference: String,
    area: Option<(Area, (i32, i32))>,
}

impl RequestedPlacement {
    /// Describes the position part of `params`: with an anchor, the anchor (and its offset);
    /// otherwise `pos`, which wins over `offset` as in `calculate_rect_from_placement`, or
    /// `offset`, worded as an offset. `None` when none of the three is set. An anchor at the cursor is measured from
    /// the pointer, so it names no area.
    pub fn from_params(params: &PlacementParams) -> Option<Self> {
        use clap::ValueEnum;
        let fmt = |(x, y): (i32, i32)| format!("({}, {})", x, y);
        let (reference, measured_from_area) = if let Some(anchor) = params.anchor {
            let name = anchor
                .to_possible_value()
                .map(|v| v.get_name().to_string())
                .unwrap_or_else(|| format!("{:?}", anchor));
            let mut text = format!("anchor {}", name);
            if let Some(off) = params.offset {
                text.push_str(&format!(", offset {}", fmt(off)));
            }
            (text, anchor != spawn_at_core::geometry::Anchor::Cursor)
        } else {
            // `-p` and `-o` are aliases; the spawn command puts the value in `pos` when there is
            // no anchor, so both flags read as "offset" here.
            let p = params.pos.or(params.offset)?;
            (format!("offset {}", fmt(p)), true)
        };
        let area = measured_from_area.then(|| {
            let kind = params.area.unwrap_or_default();
            let origin = (params.workarea.x, params.workarea.y);
            (kind, origin)
        });
        Some(Self { reference, area })
    }

    /// `offset (100, 100) in workarea (origin 0, 40)`; the origin is left out for `unbounded`
    /// and the whole area clause for a cursor anchor.
    fn describe(&self) -> String {
        match self.area {
            None => self.reference.clone(),
            Some((Area::Unbounded, _)) => format!("{} in unbounded", self.reference),
            Some((kind, (ox, oy))) => {
                format!("{} in {} (origin {}, {})", self.reference, kind, ox, oy)
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Diagnostic {
    /// Window mapped/transformed successfully at target position and size.
    PlacedSuccess {
        pos: (i32, i32),
        size: (u32, u32),
        is_transform: bool,
        /// What was asked for, so the message can show it next to the absolute `pos`. `None`
        /// when the request had no position (only a size).
        requested: Option<RequestedPlacement>,
    },
    /// The requested size was below toolkit minimums and was expanded.
    SizeRaisedToMinimum {
        requested: (u32, u32),
        minimum: Option<(u32, u32)>,
        actual: (u32, u32),
        placed_pos: (i32, i32),
    },
    /// Final size differs from requested size without a known toolkit minimum.
    FinalSizeDiffers {
        requested: (u32, u32),
        actual: (u32, u32),
        placed_pos: (i32, i32),
    },
    /// Window was not positioned at target, with cause if known.
    PositionNotReached {
        actual_pos: (i32, i32),
        actual_size: (u32, u32),
        expected_pos: (i32, i32),
        requested_size: Option<(u32, u32)>,
        clamped_to_workarea: bool,
        area: Option<Area>,
        is_transform: bool,
        workarea: Rect,
    },
    /// Window placed off-screen because clamping was disabled (`--clamp false`).
    OffScreenUnclamped {
        actual_pos: (i32, i32),
        actual_size: (u32, u32),
    },
    /// Window never mapped within the timeout duration.
    // Nothing outside tests constructs this yet; its level, message and tests exist, so it is
    // kept as the message to use once a caller reports a window that never appeared.
    #[allow(dead_code)]
    WindowNeverMapped {
        app_hint: String,
        pid: u32,
        timeout_ms: u64,
    },
    /// The app reused a pre-existing window rather than creating a new one.
    ReusedExistingWindow {
        class: String,
        title: String,
        pid: Option<u32>,
    },
}

impl Diagnostic {
    pub fn level(&self) -> DiagnosticLevel {
        match self {
            Diagnostic::PlacedSuccess { .. } => DiagnosticLevel::Info,
            Diagnostic::SizeRaisedToMinimum { .. } => DiagnosticLevel::Info,
            Diagnostic::FinalSizeDiffers { .. } => DiagnosticLevel::Info,
            Diagnostic::PositionNotReached {
                clamped_to_workarea,
                area,
                ..
            } => {
                if *clamped_to_workarea || *area == Some(Area::Unbounded) {
                    DiagnosticLevel::Info
                } else {
                    DiagnosticLevel::Warning
                }
            }
            Diagnostic::OffScreenUnclamped { .. } => DiagnosticLevel::Warning,
            Diagnostic::WindowNeverMapped { .. } => DiagnosticLevel::Warning,
            Diagnostic::ReusedExistingWindow { .. } => DiagnosticLevel::Warning,
        }
    }

    pub fn message_body(&self) -> String {
        match self {
            Diagnostic::PlacedSuccess {
                pos,
                size,
                is_transform,
                requested,
            } => {
                let verb = if *is_transform {
                    "transformed"
                } else {
                    "mapped"
                };
                match requested {
                    Some(r) => format!(
                        "Window {} at final size ({}x{}), {} -> screen position ({}, {}).",
                        verb,
                        size.0,
                        size.1,
                        r.describe(),
                        pos.0,
                        pos.1
                    ),
                    None => format!(
                        "Window {} at final size ({}x{}), screen position ({}, {}).",
                        verb, size.0, size.1, pos.0, pos.1
                    ),
                }
            }
            Diagnostic::SizeRaisedToMinimum {
                requested,
                minimum: _,
                actual,
                placed_pos,
            } => {
                let raised_w = actual.0 > requested.0;
                let raised_h = actual.1 > requested.1;
                if raised_w && !raised_h {
                    format!(
                        "Requested size ({}x{}); window minimum width is {}, placed at ({}, {}) [{}x{}].",
                        requested.0, requested.1, actual.0, placed_pos.0, placed_pos.1, actual.0, actual.1
                    )
                } else if !raised_w && raised_h {
                    format!(
                        "Requested size ({}x{}); window minimum height is {}, placed at ({}, {}) [{}x{}].",
                        requested.0, requested.1, actual.1, placed_pos.0, placed_pos.1, actual.0, actual.1
                    )
                } else {
                    format!(
                        "Requested size ({}x{}); window minimum is {}x{}, placed at ({}, {}) [{}x{}].",
                        requested.0, requested.1, actual.0, actual.1, placed_pos.0, placed_pos.1, actual.0, actual.1
                    )
                }
            }
            Diagnostic::FinalSizeDiffers {
                requested,
                actual,
                placed_pos,
            } => {
                format!(
                    "Requested size ({}x{}), final size is {}x{}; placed at ({}, {}) [{}x{}].",
                    requested.0,
                    requested.1,
                    actual.0,
                    actual.1,
                    placed_pos.0,
                    placed_pos.1,
                    actual.0,
                    actual.1
                )
            }
            Diagnostic::PositionNotReached {
                actual_pos,
                actual_size,
                expected_pos,
                requested_size,
                clamped_to_workarea,
                area,
                is_transform,
                workarea,
            } => {
                let area_kind = area.unwrap_or(Area::Workarea);
                if *clamped_to_workarea {
                    let (ref_x, ref_y) = match area_kind {
                        Area::Unbounded => (0, 0),
                        Area::Screen | Area::Workarea => (workarea.x, workarea.y),
                    };
                    let req_rel = (expected_pos.0 - ref_x, expected_pos.1 - ref_y);
                    let clamped_rel = (actual_pos.0 - ref_x, actual_pos.1 - ref_y);
                    let show_screen = actual_pos != &clamped_rel;
                    let screen_suffix = if show_screen {
                        format!(" [screen ({}, {})]", actual_pos.0, actual_pos.1)
                    } else {
                        String::new()
                    };

                    match area_kind {
                        Area::Workarea => {
                            format!(
                                "Requested ({}, {}) in the work area; clamped to ({}, {}){}.",
                                req_rel.0, req_rel.1, clamped_rel.0, clamped_rel.1, screen_suffix
                            )
                        }
                        Area::Screen => {
                            format!(
                                "Requested ({}, {}) on the screen; clamped to ({}, {}){}.",
                                req_rel.0, req_rel.1, clamped_rel.0, clamped_rel.1, screen_suffix
                            )
                        }
                        Area::Unbounded => {
                            format!(
                                "Requested ({}, {}) on the desktop; clamped to ({}, {}).",
                                req_rel.0, req_rel.1, clamped_rel.0, clamped_rel.1
                            )
                        }
                    }
                } else {
                    let prefix = if *is_transform {
                        "Window at"
                    } else {
                        "Window mapped at"
                    };
                    if area_kind == Area::Unbounded {
                        return format!(
                            "{} ({}, {}) [{}x{}]; compositor adjusted position from requested ({}, {}) to maintain visibility.",
                            prefix,
                            actual_pos.0,
                            actual_pos.1,
                            actual_size.0,
                            actual_size.1,
                            expected_pos.0,
                            expected_pos.1
                        );
                    }
                    let mut msg = format!(
                        "{} ({}, {}) [{}x{}] but expected position was ({}, {}).",
                        prefix,
                        actual_pos.0,
                        actual_pos.1,
                        actual_size.0,
                        actual_size.1,
                        expected_pos.0,
                        expected_pos.1
                    );
                    if let Some(req) = requested_size {
                        if req.0 != actual_size.0 || req.1 != actual_size.1 {
                            msg.push_str(&format!(
                                " Final size differs from the requested size ({}x{}); window was not positioned at target.",
                                req.0, req.1
                            ));
                            return msg;
                        }
                    }
                    msg.push_str(" Window was not positioned at target.");
                    msg
                }
            }
            Diagnostic::OffScreenUnclamped {
                actual_pos,
                actual_size,
            } => {
                format!(
                    "Window positioned off-screen at ({}, {}) [{}x{}] (--clamp false).",
                    actual_pos.0, actual_pos.1, actual_size.0, actual_size.1
                )
            }
            Diagnostic::WindowNeverMapped {
                app_hint,
                pid,
                timeout_ms,
            } => {
                format!(
                    "Timed out waiting for window to map: Window matching app hint '{}' (PID: {}) did not appear within {}ms.",
                    app_hint, pid, timeout_ms
                )
            }
            Diagnostic::ReusedExistingWindow { class, title, pid } => {
                let pid_str = pid.map(|p| format!(" (PID: {})", p)).unwrap_or_default();
                format!(
                    "Application reused an existing window{}: class '{}', title '{}'. Spawn-at does not reposition pre-existing windows on spawn.",
                    pid_str, class, title
                )
            }
        }
    }

    #[cfg(test)]
    pub fn format_message_with_capability(&self, cap: ColorCapability) -> String {
        format_message_with_capability(self.level(), &self.message_body(), cap)
    }

    #[cfg(test)]
    pub fn format_message(&self) -> String {
        self.format_message_with_capability(detect_color_capability())
    }
}

pub fn render_diagnostic(diag: &Diagnostic) {
    render_diagnostic_message(diag.level(), &diag.message_body());
}

/// Evaluates a window's final placed geometry against the desired placement parameters,
/// returning the appropriate diagnostics.
pub fn evaluate_placement_diagnostics_for_action(
    params: &PlacementParams,
    actual_rect: Rect,
    min_size: Option<(u32, u32)>,
    size_raised: bool,
    is_transform: bool,
) -> Vec<Diagnostic> {
    let mut diags = Vec::new();

    let has_move = params.pos.is_some() || params.anchor.is_some();
    if !has_move {
        let size_differs = params
            .size
            .is_some_and(|req| req.0 != actual_rect.width || req.1 != actual_rect.height);

        if size_differs {
            let requested = params.size.unwrap();
            let is_raised = size_raised
                || min_size.is_some()
                || actual_rect.width > requested.0
                || actual_rect.height > requested.1;
            if is_raised {
                diags.push(Diagnostic::SizeRaisedToMinimum {
                    requested,
                    minimum: min_size.or(Some((actual_rect.width, actual_rect.height))),
                    actual: (actual_rect.width, actual_rect.height),
                    placed_pos: (actual_rect.x, actual_rect.y),
                });
            } else {
                diags.push(Diagnostic::FinalSizeDiffers {
                    requested,
                    actual: (actual_rect.width, actual_rect.height),
                    placed_pos: (actual_rect.x, actual_rect.y),
                });
            }
        } else {
            diags.push(Diagnostic::PlacedSuccess {
                pos: (actual_rect.x, actual_rect.y),
                size: (actual_rect.width, actual_rect.height),
                is_transform,
                requested: RequestedPlacement::from_params(params),
            });
        }
        return diags;
    }

    // The expected position must be computed with the ACTUAL final size and the same clamp/anchor/area
    let mut params_for_actual = params.clone();
    params_for_actual.size = Some((actual_rect.width, actual_rect.height));
    let expected_for_actual =
        calculate_rect_from_placement(&params_for_actual, actual_rect.width, actual_rect.height);

    let is_maximized_like = params.area != Some(Area::Unbounded)
        && params.workarea.width > 0
        && params.workarea.height > 0
        && actual_rect.width >= params.workarea.width
        && actual_rect.height >= params.workarea.height;
    let requested_is_maximized = params.area != Some(Area::Unbounded)
        && params.workarea.width > 0
        && params.workarea.height > 0
        && params
            .size
            .is_some_and(|(w, h)| w >= params.workarea.width && h >= params.workarea.height);

    let pos_reached = (!is_maximized_like || requested_is_maximized)
        && (actual_rect.x - expected_for_actual.x).abs() <= 1
        && (actual_rect.y - expected_for_actual.y).abs() <= 1;

    if pos_reached {
        // When explicit `--pos` or `--anchor` was requested and clamp altered the coordinates:
        if params.clamp {
            let mut params_unclamped = params_for_actual.clone();
            params_unclamped.clamp = false;
            let unclamped_for_actual = calculate_rect_from_placement(
                &params_unclamped,
                actual_rect.width,
                actual_rect.height,
            );
            if unclamped_for_actual.x != expected_for_actual.x
                || unclamped_for_actual.y != expected_for_actual.y
            {
                diags.push(Diagnostic::PositionNotReached {
                    actual_pos: (actual_rect.x, actual_rect.y),
                    actual_size: (actual_rect.width, actual_rect.height),
                    expected_pos: (unclamped_for_actual.x, unclamped_for_actual.y),
                    requested_size: params.size,
                    clamped_to_workarea: true,
                    area: params.area,
                    is_transform,
                    workarea: params.workarea,
                });
                return diags;
            }
        }

        let size_differs = params
            .size
            .is_some_and(|req| req.0 != actual_rect.width || req.1 != actual_rect.height);

        if size_differs {
            let requested = params.size.unwrap();
            let is_raised = size_raised
                || min_size.is_some()
                || actual_rect.width > requested.0
                || actual_rect.height > requested.1;
            if is_raised {
                diags.push(Diagnostic::SizeRaisedToMinimum {
                    requested,
                    minimum: min_size.or(Some((actual_rect.width, actual_rect.height))),
                    actual: (actual_rect.width, actual_rect.height),
                    placed_pos: (actual_rect.x, actual_rect.y),
                });
            } else {
                diags.push(Diagnostic::FinalSizeDiffers {
                    requested,
                    actual: (actual_rect.width, actual_rect.height),
                    placed_pos: (actual_rect.x, actual_rect.y),
                });
            }
        } else {
            diags.push(Diagnostic::PlacedSuccess {
                pos: (actual_rect.x, actual_rect.y),
                size: (actual_rect.width, actual_rect.height),
                is_transform,
                requested: RequestedPlacement::from_params(params),
            });
        }
    } else {
        // Position was not reached (real mismatch)
        let is_off_screen = !params.clamp
            && params.area != Some(Area::Unbounded)
            && (actual_rect.x < params.workarea.x || actual_rect.y < params.workarea.y);
        if is_off_screen {
            diags.push(Diagnostic::OffScreenUnclamped {
                actual_pos: (actual_rect.x, actual_rect.y),
                actual_size: (actual_rect.width, actual_rect.height),
            });
        } else {
            let expected_pos = (expected_for_actual.x, expected_for_actual.y);
            diags.push(Diagnostic::PositionNotReached {
                actual_pos: (actual_rect.x, actual_rect.y),
                actual_size: (actual_rect.width, actual_rect.height),
                expected_pos,
                requested_size: params.size,
                clamped_to_workarea: false,
                area: params.area,
                is_transform,
                workarea: params.workarea,
            });
        }
    }

    diags
}

/// Evaluates a window's final placed geometry against the desired placement parameters.
#[cfg(test)]
pub fn evaluate_placement_diagnostics(
    params: &PlacementParams,
    actual_rect: Rect,
    min_size: Option<(u32, u32)>,
    size_raised: bool,
) -> Vec<Diagnostic> {
    evaluate_placement_diagnostics_for_action(params, actual_rect, min_size, size_raised, false)
}

/// Unified entrypoint called by `spawn` after applying placement.
pub fn verify_and_report_placement(
    params: &PlacementParams,
    actual_rect: Rect,
    min_size: Option<(u32, u32)>,
    size_raised: bool,
) {
    let diags = evaluate_placement_diagnostics_for_action(
        params,
        actual_rect,
        min_size,
        size_raised,
        false,
    );
    for diag in diags {
        render_diagnostic(&diag);
    }
}

/// Unified entrypoint called by `transform` after applying placement.
pub fn verify_and_report_transform(
    params: &PlacementParams,
    actual_rect: Rect,
    min_size: Option<(u32, u32)>,
    size_raised: bool,
) {
    let diags =
        evaluate_placement_diagnostics_for_action(params, actual_rect, min_size, size_raised, true);
    for diag in diags {
        render_diagnostic(&diag);
    }
}

#[cfg(test)]
mod tests;
