//! # Centralized Diagnostics Layer
//!
//! Provides typed diagnostic messages and a unified reporting pipeline for both
//! `spawn` and `transform` commands across all platforms.

use std::io::IsTerminal;

/// How serious a message is; it picks the label and its colour.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiagnosticLevel {
    Info,
    Warning,
    Error,
}

/// How much colour the output stream can show: none, the basic ANSI set, 256 colours or
/// 24-bit.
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

/// Test only: from now on keep this thread's messages in memory, for
/// [`take_captured_diagnostics`].
#[cfg(test)]
pub fn start_capturing_diagnostics() {
    DIAGNOSTIC_SINK.with(|sink| {
        *sink.borrow_mut() = Some(Vec::new());
    });
}

/// Test only: the messages kept since [`start_capturing_diagnostics`], and capture stops.
/// `None` when it was not started.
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

mod evaluate;
mod message;
pub use evaluate::*;
pub use message::*;

/// Prints one [`Diagnostic`] with the label of its level.
pub fn render_diagnostic(diag: &Diagnostic) {
    render_diagnostic_message(diag.level(), &diag.message_body());
}

#[cfg(test)]
mod tests;
