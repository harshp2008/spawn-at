//! The "update available" box printed after a command, and the rules for showing it.

use super::*;
use crate::config::Config;
use std::io::IsTerminal;

use crate::diagnostics::ColorCapability;

/// Strips ANSI CSI color escape sequences from a string.
pub fn strip_ansi(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\x1b' {
            if chars.peek() == Some(&'[') {
                chars.next();
                for ch in chars.by_ref() {
                    if ch.is_ascii_alphabetic() {
                        break;
                    }
                }
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// Computes visible character width in terminal columns (excluding ANSI escapes).
pub fn visible_width(s: &str) -> usize {
    strip_ansi(s).chars().count()
}

/// Checks whether the environment supports UTF-8 box-drawing characters.
pub fn supports_utf8() -> bool {
    let lang = std::env::var("LC_ALL")
        .or_else(|_| std::env::var("LC_CTYPE"))
        .or_else(|_| std::env::var("LANG"))
        .unwrap_or_default()
        .to_uppercase();
    !(lang == "C" || lang == "POSIX")
}

/// Queries current terminal width in columns if available.
pub fn terminal_width() -> Option<usize> {
    if let Ok(cols) = std::env::var("COLUMNS") {
        if let Ok(w) = cols.parse::<usize>() {
            if w > 0 {
                return Some(w);
            }
        }
    }
    #[cfg(unix)]
    unsafe {
        let mut winsize = libc::winsize {
            ws_row: 0,
            ws_col: 0,
            ws_xpixel: 0,
            ws_ypixel: 0,
        };
        if libc::ioctl(libc::STDERR_FILENO, libc::TIOCGWINSZ, &mut winsize) == 0
            && winsize.ws_col > 0
        {
            return Some(winsize.ws_col as usize);
        }
        if libc::ioctl(libc::STDOUT_FILENO, libc::TIOCGWINSZ, &mut winsize) == 0
            && winsize.ws_col > 0
        {
            return Some(winsize.ws_col as usize);
        }
    }
    None
}

/// Formats the update banner in npm update-notifier style with exact multi-color hierarchy.
pub fn format_update_banner(
    current: &str,
    latest: &str,
    cap: ColorCapability,
    utf8: bool,
    term_width: Option<usize>,
) -> String {
    let clean_current = current.trim().trim_start_matches('v');
    let clean_latest = latest.trim().trim_start_matches('v');

    let cur_semver = parse_semver(clean_current);
    let lat_semver = parse_semver(clean_latest);

    let compat_note_str = if let (Some(ref c), Some(ref l)) = (cur_semver, lat_semver) {
        if is_v01_to_v02_upgrade(c, l) {
            Some("Note: The v0.2 CLI is not compatible with v0.1 commands")
        } else {
            None
        }
    } else {
        None
    };

    let arrow = if utf8 { "→" } else { "->" };

    let (line1, line2, compat_line) = match cap {
        ColorCapability::Disabled => {
            let l1 = format!(
                "Update available  {} {} {}",
                clean_current, arrow, clean_latest
            );
            let l2 = "Run  spawn-at update  to update".to_string();
            let l3 = compat_note_str.map(|s| s.to_string());
            (l1, l2, l3)
        }
        ColorCapability::Basic => {
            let l1 = format!(
                "Update available  \x1b[2m{}\x1b[0m {} \x1b[32m{}\x1b[0m",
                clean_current, arrow, clean_latest
            );
            let l2 = "Run  \x1b[36mspawn-at update\x1b[0m  to update".to_string();
            let l3 = compat_note_str.map(|s| format!("\x1b[33m{}\x1b[0m", s));
            (l1, l2, l3)
        }
        ColorCapability::Color256 => {
            let l1 = format!(
                "Update available  \x1b[2m{}\x1b[0m {} \x1b[32m{}\x1b[0m",
                clean_current, arrow, clean_latest
            );
            let l2 = "Run  \x1b[36mspawn-at update\x1b[0m  to update".to_string();
            let l3 = compat_note_str.map(|s| format!("\x1b[38;5;208m{}\x1b[0m", s));
            (l1, l2, l3)
        }
        ColorCapability::TrueColor => {
            let l1 = format!(
                "Update available  \x1b[2m{}\x1b[0m {} \x1b[32m{}\x1b[0m",
                clean_current, arrow, clean_latest
            );
            let l2 = "Run  \x1b[36mspawn-at update\x1b[0m  to update".to_string();
            let l3 = compat_note_str.map(|s| format!("\x1b[38;2;255;140;0m{}\x1b[0m", s));
            (l1, l2, l3)
        }
    };

    let w1 = visible_width(&line1);
    let w2 = visible_width(&line2);
    let w3 = compat_line.as_ref().map(|l| visible_width(l)).unwrap_or(0);
    let content_max = std::cmp::max(w1, std::cmp::max(w2, w3));
    let inner_width = content_max + 6; // 3 left spaces + 3 right spaces

    let total_box_width = inner_width + 4; // 2 indent spaces + 2 border columns

    // Fall back to plain text if terminal is narrower than box
    if let Some(tw) = term_width {
        if tw < total_box_width {
            let mut fallback = match cap {
                ColorCapability::Disabled => {
                    format!(
                        "Update available: {} {} {}\nRun 'spawn-at update' to update",
                        clean_current, arrow, clean_latest
                    )
                }
                _ => {
                    format!("Update available: \x1b[2m{}\x1b[0m {} \x1b[32m{}\x1b[0m\nRun \x1b[36mspawn-at update\x1b[0m to update", clean_current, arrow, clean_latest)
                }
            };
            if let Some(ref note) = compat_line {
                fallback.push('\n');
                fallback.push_str(note);
            }
            return fallback;
        }
    }

    let (tl, tr, bl, br, h, v) = if utf8 {
        ("╭", "╮", "╰", "╯", "─", "│")
    } else {
        ("+", "+", "+", "+", "-", "|")
    };

    let (border_col, border_rst) = match cap {
        ColorCapability::Disabled => ("", ""),
        _ => ("\x1b[33m", "\x1b[0m"),
    };

    let bar_left = format!("  {border_col}{v}{border_rst}   ");
    let bar_right = format!("{border_col}{v}{border_rst}\n");
    let empty_row = format!(
        "  {border_col}{v}{border_rst}{}{border_col}{v}{border_rst}\n",
        " ".repeat(inner_width)
    );

    let mut out = String::new();
    out.push_str(&format!(
        "  {border_col}{tl}{}{tr}{border_rst}\n",
        h.repeat(inner_width)
    ));
    out.push_str(&empty_row);

    let pad1 = inner_width.saturating_sub(w1 + 3);
    out.push_str(&format!("{bar_left}{line1}{}{bar_right}", " ".repeat(pad1)));

    let pad2 = inner_width.saturating_sub(w2 + 3);
    out.push_str(&format!("{bar_left}{line2}{}{bar_right}", " ".repeat(pad2)));

    if let Some(ref line3) = compat_line {
        let pad3 = inner_width.saturating_sub(w3 + 3);
        out.push_str(&format!("{bar_left}{line3}{}{bar_right}", " ".repeat(pad3)));
    }

    out.push_str(&empty_row);
    out.push_str(&format!(
        "  {border_col}{bl}{}{br}{border_rst}",
        h.repeat(inner_width)
    ));

    out
}

/// Renders the npm update-notifier style boxed update banner at the bottom of standard command output.
pub fn render_boxed_notice(current: &str, latest: &str) {
    let cap = crate::diagnostics::detect_color_capability();
    let banner = format_update_banner(current, latest, cap, supports_utf8(), terminal_width());
    eprintln!("\n{}", banner);
}

/// Checks whether update notification should be rendered (stderr and stdout are TTYs, notify enabled).
pub fn should_render_update_notice(stderr_is_tty: bool, stdout_is_tty: bool, notify: bool) -> bool {
    stderr_is_tty && stdout_is_tty && notify
}

/// Hook called at the end of `main()` to render update notifications if appropriate.
pub fn render_update_notice_if_available() {
    // 1. Must be an interactive TTY on both stderr and stdout
    if !should_render_update_notice(
        std::io::stderr().is_terminal(),
        std::io::stdout().is_terminal(),
        true,
    ) {
        return;
    }

    // 2. Load configuration
    let mut cfg = Config::load_or_default();
    if !cfg.update.notify {
        return;
    }

    // 3. Trigger 24h background check if due
    trigger_background_check_if_needed(&mut cfg);

    // 4. Running version must be parseable semver
    let running_semver = match get_running_semver() {
        Some(v) => v,
        None => {
            update_debug!("[spawn-at-debug] Running build version is not parseable semver; suppressing update banner.");
            return;
        }
    };

    // 5. Look up cached candidate for current channel
    let channel = normalize_channel(&cfg.update.channel);
    let cached_tag = match cfg.update.cached_version_for_channel(channel) {
        Some(t) => t,
        None => return,
    };

    let cached_semver = match parse_semver(cached_tag) {
        Some(v) => v,
        None => return,
    };

    // 6. Compare strictly against running version at display time
    if cached_semver > running_semver {
        render_boxed_notice(&format!("{}", running_semver), cached_tag);
    }
}
