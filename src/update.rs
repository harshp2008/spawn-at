//! # Update Manager & Release Checker
//!
//! Handles manual upgrades (`spawn-at update`), periodic 24-hour background release checks,
//! semver-based release filtering, and update notifications.

use crate::config::{current_timestamp_secs, Config};
use clap::Args;
use dialoguer::Select;
use serde::Deserialize;
use std::ffi::OsString;
use std::fs;
use std::io::IsTerminal;
use std::path::{Path, PathBuf};
use std::process::Command;

#[macro_export]
macro_rules! update_debug {
    ($($arg:tt)*) => {
        if std::env::var("SPAWN_AT_DEBUG").map(|v| v == "1" || v == "true").unwrap_or(false) {
            eprintln!($($arg)*);
        }
    };
}

/// Command-line arguments for the `spawn-at update` subcommand.
#[derive(Args, Debug, Clone, Default)]
pub struct UpdateArgs {
    /// Only check GitHub for available updates without downloading or installing
    #[arg(long)]
    pub check: bool,

    /// Override the configured release channel: 'stable' (official) or 'beta' (includes pre-releases)
    #[arg(long)]
    pub channel: Option<String>,

    /// Force re-download and reinstall even if already on the latest version
    #[arg(long)]
    pub force: bool,

    /// Run non-interactively without prompting
    #[arg(long)]
    pub headless: bool,
}

/// GitHub release representation from the GitHub REST API.
#[derive(Deserialize, Debug, Clone)]
pub struct GitHubRelease {
    pub tag_name: String,
    pub prerelease: bool,
    pub draft: bool,
    pub assets: Vec<GitHubAsset>,
}

/// Asset attached to a GitHub release.
#[derive(Deserialize, Debug, Clone)]
pub struct GitHubAsset {
    pub name: String,
    pub browser_download_url: String,
}

/// Returns the dynamic version string formatted for `spawn-at -V` / `--version`.
pub fn get_version_display() -> String {
    version_display(
        option_env!("SPAWN_AT_VERSION"),
        env!("CARGO_PKG_VERSION"),
        option_env!("SPAWN_AT_LAST_RELEASE").unwrap_or("v0.1.0"),
        option_env!("SPAWN_AT_COMMIT_ID").unwrap_or("unknown"),
    )
}

/// The `-V` text. A release build (`tag` is the version `build.rs` took from the exact git tag)
/// is `spawn-at <tag>`, one line. Any other build is four lines: `DEV BUILD <crate version>`, the
/// last release, a rule and `Previous Commit ID: <commit>`.
///
/// Readers of this text, each looking only at the first line or at the commit line: the
/// installer of Win11Clip (`^spawn-at <semver>$`, so a dev build must NOT start with `spawn-at `),
/// `platform::upgrade::parse_version_output` (first line starts with `DEV BUILD`) and the
/// preflight of `spawn-at-verify` (a line starting `Previous Commit ID:`).
fn version_display(
    tag: Option<&str>,
    crate_version: &str,
    last_release: &str,
    commit_id: &str,
) -> String {
    match tag {
        Some(ver) => format!("spawn-at {}", ver),
        None => format!(
            "DEV BUILD {}\nlast release was {}\n-----------------------------------------------------------------\nPrevious Commit ID: {}",
            crate_version, last_release, commit_id
        ),
    }
}

/// Returns the normalized version tag representing the currently running binary.
pub fn get_current_release_tag() -> String {
    if let Some(ver) = option_env!("SPAWN_AT_VERSION") {
        let clean = ver.trim().trim_start_matches('v');
        format!("v{}", clean)
    } else {
        "dev".to_string()
    }
}

/// Parses a version string into a `semver::Version` after stripping leading 'v'.
pub fn parse_semver(v: &str) -> Option<semver::Version> {
    let clean = v.trim().trim_start_matches('v');
    semver::Version::parse(clean).ok()
}

/// Returns the parsed semver version of the currently running build if parseable.
pub fn get_running_semver() -> Option<semver::Version> {
    if let Some(ver) = option_env!("SPAWN_AT_VERSION") {
        parse_semver(ver)
    } else {
        None
    }
}

/// Normalizes and validates the configured release channel.
///
/// `stable` and `beta` are the two channels. `all` is the name 0.2.0-alpha used for `beta`: it is
/// read as `beta`, so a config file written by the alpha keeps offering pre-releases. Any other
/// value (including an empty one) falls back to `stable`, as before.
pub fn normalize_channel(ch: &str) -> &'static str {
    match ch.trim().to_ascii_lowercase().as_str() {
        "stable" => "stable",
        "beta" | "all" => "beta",
        other => {
            update_debug!(
                "[spawn-at-debug] Unrecognized or missing channel '{}', defaulting to 'stable'",
                other
            );
            "stable"
        }
    }
}

/// The line printed when the deprecated channel name `all` is given on the command line.
pub const CHANNEL_ALL_NOTICE: &str = "'all' is deprecated and now means 'beta'.";

/// True when `ch` is the deprecated spelling `all` (any case, surrounding spaces ignored).
pub fn is_deprecated_channel_alias(ch: &str) -> bool {
    ch.trim().eq_ignore_ascii_case("all")
}

/// The channel name `install` writes to the config file for `--update-channel <arg>`: always
/// `stable` or `beta` (`all` becomes `beta`; no argument or an unknown value becomes `stable`).
pub fn channel_to_write(arg: Option<&str>) -> &'static str {
    arg.map(normalize_channel).unwrap_or("stable")
}

/// Checks whether an upgrade from `current` to `target` traverses v0.1.x to v0.2.x+.
pub fn is_v01_to_v02_upgrade(current: &semver::Version, target: &semver::Version) -> bool {
    current.major == 0 && current.minor == 1 && target.major == 0 && target.minor >= 2
}

/// Identifies the best eligible update candidate according to channel rules and SemVer 2.0.0.
pub fn find_update_candidate<'a>(
    releases: &'a [GitHubRelease],
    channel: &str,
    running_version: Option<&str>,
) -> Option<(&'a GitHubRelease, semver::Version)> {
    let running_semver = match running_version.and_then(parse_semver) {
        Some(v) => v,
        None => {
            update_debug!("[spawn-at-debug] Running build version is not parseable semver; suppressing update check");
            return None;
        }
    };

    let effective_channel = normalize_channel(channel);

    let mut eligible: Vec<(&'a GitHubRelease, semver::Version)> = Vec::new();

    for release in releases {
        if release.draft {
            continue;
        }
        if effective_channel == "stable" && release.prerelease {
            continue;
        }
        let semver_val = match parse_semver(&release.tag_name) {
            Some(v) => v,
            None => continue,
        };

        if semver_val > running_semver {
            eligible.push((release, semver_val));
        }
    }

    eligible.into_iter().max_by(|a, b| a.1.cmp(&b.1))
}

/// Runs `curl` for one GitHub API address. It gives up after 10 s without a connection and after
/// 60 s in all, so a lookup on a dead network fails instead of hanging.
fn curl_api(url: &str) -> Result<std::process::Output, String> {
    Command::new("curl")
        .args([
            "-fsSL",
            "--connect-timeout",
            "10",
            "--max-time",
            "60",
            "-H",
            "User-Agent: spawn-at",
            url,
        ])
        .output()
        .map_err(|e| format!("Failed to execute curl: {}", e))
}

/// Queries GitHub `/releases/latest` for the newest official stable release.
pub fn fetch_github_latest_release() -> Result<Option<GitHubRelease>, String> {
    let output = curl_api("https://api.github.com/repos/harshp2008/spawn-at/releases/latest")?;

    if !output.status.success() {
        return Err(format!(
            "GitHub API query failed with status {}: {}",
            output.status,
            String::from_utf8_lossy(&output.stderr)
        ));
    }

    let release: GitHubRelease = serde_json::from_slice(&output.stdout)
        .map_err(|e| format!("Failed to parse GitHub release response: {}", e))?;

    Ok(Some(release))
}

/// Queries the GitHub API for releases list of `harshp2008/spawn-at`.
pub fn fetch_github_releases() -> Result<Vec<GitHubRelease>, String> {
    let output = curl_api("https://api.github.com/repos/harshp2008/spawn-at/releases")?;

    if !output.status.success() {
        return Err(format!(
            "GitHub API query failed with status {}: {}",
            output.status,
            String::from_utf8_lossy(&output.stderr)
        ));
    }

    let releases: Vec<GitHubRelease> = serde_json::from_slice(&output.stdout)
        .map_err(|e| format!("Failed to parse GitHub releases response: {}", e))?;

    Ok(releases)
}

/// Resolves the candidate release based on the configured channel and current build version.
pub fn resolve_target_release(
    channel: &str,
    running_ver_str: Option<&str>,
) -> Result<Option<GitHubRelease>, String> {
    let effective_channel = normalize_channel(channel);
    let releases = if effective_channel == "stable" {
        match fetch_github_latest_release() {
            Ok(Some(r)) => vec![r],
            Ok(None) => vec![],
            Err(e) => {
                // If /releases/latest fails, fallback to full releases list
                update_debug!("[spawn-at-debug] Latest release endpoint failed, falling back to /releases: {}", e);
                fetch_github_releases()?
            }
        }
    } else {
        fetch_github_releases()?
    };

    Ok(
        find_update_candidate(&releases, effective_channel, running_ver_str)
            .map(|(r, _)| r.clone()),
    )
}

/// Resolves the latest available release for the channel unconditionally (for force installations).
pub fn resolve_latest_release_for_channel(channel: &str) -> Result<Option<GitHubRelease>, String> {
    let effective_channel = normalize_channel(channel);
    if effective_channel == "stable" {
        let rel_opt = fetch_github_latest_release()?;
        if let Some(ref r) = rel_opt {
            if !r.draft && !r.prerelease && parse_semver(&r.tag_name).is_some() {
                return Ok(Some(r.clone()));
            }
        }
    }

    let releases = fetch_github_releases()?;
    let candidate = releases
        .into_iter()
        .filter(|r| !r.draft)
        .filter(|r| {
            if effective_channel == "stable" {
                !r.prerelease
            } else {
                true
            }
        })
        .filter_map(|r| parse_semver(&r.tag_name).map(|v| (r, v)))
        .max_by(|a, b| a.1.cmp(&b.1))
        .map(|(r, _)| r);

    Ok(candidate)
}

/// Triggers a non-blocking background process to query GitHub if the cache is older than 24 hours.
pub fn trigger_background_check_if_needed(cfg: &mut Config) {
    if !cfg.update.auto_check {
        return;
    }

    let now = current_timestamp_secs();
    let elapsed = now.saturating_sub(cfg.update.last_check_time);

    // 24 hours = 86400 seconds
    if elapsed > 86400 {
        cfg.update.last_check_time = now;
        let _ = cfg.save();

        if let Ok(exe) = std::env::current_exe() {
            let mut bg_cmd = Command::new(exe);
            bg_cmd
                .args(["update", "--check", "--headless"])
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null());
            crate::platform::host().detach_child(&mut bg_cmd);
            let _ = bg_cmd.spawn();
        }
    }
}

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

/// The name of the release asset for a build target: `spawn-at-<target triple>.tar.gz`, for
/// example `spawn-at-x86_64-unknown-linux-gnu.tar.gz` (the only one released so far).
pub fn asset_name_for(target: &str) -> String {
    format!("spawn-at-{target}.tar.gz")
}

/// What the second of two overlapping `update --headless` runs prints before it exits 0.
pub const UPGRADE_BUSY: &str = "another spawn-at update is already running";

/// Where the upgrade lock lives: `$XDG_STATE_HOME/spawn-at/update.lock`, or under
/// `$HOME/.local/state` when that variable is unset or relative. `None` without either.
fn upgrade_lock_path(xdg_state_home: Option<OsString>, home: Option<OsString>) -> Option<PathBuf> {
    let base = match xdg_state_home.map(PathBuf::from) {
        Some(p) if p.is_absolute() => p,
        _ => PathBuf::from(home.filter(|h| !h.is_empty())?).join(".local/state"),
    };
    Some(base.join("spawn-at").join("update.lock"))
}

/// The answer of [`lock_upgrade`].
enum UpgradeLock {
    /// Go on. The lock is held until the file is dropped; `None` when none could be taken.
    Free(Option<fs::File>),
    /// Another process holds it.
    Busy,
}

/// Takes an exclusive lock on the file at `path` without waiting. A lock that cannot be taken for
/// any other reason is a warning and the upgrade goes on: the binary is still replaced in one
/// rename, so two runs cannot leave half a program behind.
fn lock_upgrade(path: Option<&Path>) -> UpgradeLock {
    let Some(path) = path else {
        return UpgradeLock::Free(None);
    };
    let opened = path
        .parent()
        .map_or(Ok(()), fs::create_dir_all)
        .and_then(|()| {
            fs::OpenOptions::new()
                .create(true)
                .truncate(false)
                .write(true)
                .open(path)
        });
    let why = match opened {
        Ok(file) => match file.try_lock() {
            Ok(()) => return UpgradeLock::Free(Some(file)),
            Err(fs::TryLockError::WouldBlock) => return UpgradeLock::Busy,
            Err(fs::TryLockError::Error(e)) => e,
        },
        Err(e) => e,
    };
    crate::diagnostics::render_warning(&format!(
        "Could not lock '{}' ({why}); going on without the lock.",
        path.display()
    ));
    UpgradeLock::Free(None)
}

/// The path to install to, from `current_exe()`. When another process has replaced the running
/// file, Linux reports it as "/path/spawn-at (deleted)"; the install still goes to
/// "/path/spawn-at".
fn install_target(exe: PathBuf) -> PathBuf {
    match exe.to_str().and_then(|s| s.strip_suffix(" (deleted)")) {
        Some(path) => PathBuf::from(path),
        None => exe,
    }
}

/// True when there is nothing left to do: the file at the install path already is `target` or
/// newer and the run was not asked to install it again. An unknown version never counts.
fn already_installed(
    installed: Option<&semver::Version>,
    target: Option<&semver::Version>,
    reinstall: bool,
) -> bool {
    !reinstall && matches!((installed, target), (Some(have), Some(want)) if have >= want)
}

/// Puts a copy of `new_binary` (mode 0755) at `target` in one rename from a file beside it, so
/// `target` is a whole executable at every moment. On failure `target` is left as it was.
fn replace_binary(new_binary: &Path, target: &Path) -> Result<(), String> {
    let name = target.file_name().unwrap_or_default().to_string_lossy();
    let staged = target.with_file_name(format!(".{name}.new.{}", std::process::id()));
    let result = (|| -> std::io::Result<()> {
        fs::copy(new_binary, &staged)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&staged, fs::Permissions::from_mode(0o755))?;
        }
        fs::File::open(&staged)?.sync_all()?;
        fs::rename(&staged, target)
    })();
    result.map_err(|e| {
        let _ = fs::remove_file(&staged);
        format!(
            "Failed to install the new binary as '{}': {}",
            target.display(),
            e
        )
    })
}

/// The release asset that lists the SHA-256 of the others, as `sha256sum` writes it
/// (`release.yml` publishes it; releases up to 0.2.4 have none).
pub const CHECKSUM_ASSET: &str = "SHA256SUMS";

/// The hash `sums` (the text of a `SHA256SUMS` file) gives for the file called exactly `name`,
/// in lower case. `None` when no line names it with 64 hex digits.
fn expected_sha256(sums: &str, name: &str) -> Option<String> {
    sums.lines().find_map(|line| {
        let (hash, file) = line.split_once(char::is_whitespace)?;
        let file = file.trim_start();
        let file = file.strip_prefix('*').unwrap_or(file);
        let is_hash = hash.len() == 64 && hash.chars().all(|c| c.is_ascii_hexdigit());
        (is_hash && file == name).then(|| hash.to_ascii_lowercase())
    })
}

/// Checks the downloaded file at `path` against the release's `SHA256SUMS`, which is fetched
/// into `dir`. A release without that asset is a warning. With it, anything short of a match is
/// an error: the list cannot be downloaded, it does not name `asset_name`, `sha256sum` cannot
/// run, or the hashes differ.
///
/// The list comes from the same release as the file, so this finds a damaged or swapped
/// download, not a release that was published wrong.
fn verify_download(
    release: &GitHubRelease,
    asset_name: &str,
    path: &Path,
    dir: &Path,
) -> Result<(), String> {
    let Some(sums) = release.assets.iter().find(|a| a.name == CHECKSUM_ASSET) else {
        crate::diagnostics::render_warning(&format!(
            "Release {} publishes no {CHECKSUM_ASSET}; the download is not verified.",
            release.tag_name
        ));
        return Ok(());
    };
    let sums_path = dir.join(CHECKSUM_ASSET);
    let fetched = Command::new("curl")
        .args(["-fsSL", "--connect-timeout", "10", "--max-time", "60", "-o"])
        .arg(&sums_path)
        .arg(&sums.browser_download_url)
        .status()
        .map_err(|e| format!("Failed to execute curl: {}", e))?;
    if !fetched.success() {
        return Err(format!(
            "Could not download {CHECKSUM_ASSET}, so the download cannot be verified; nothing \
             was installed."
        ));
    }
    let text = fs::read_to_string(&sums_path)
        .map_err(|e| format!("Failed to read {CHECKSUM_ASSET}: {}", e))?;
    let Some(expected) = expected_sha256(&text, asset_name) else {
        return Err(format!(
            "{CHECKSUM_ASSET} of release {} has no entry for '{asset_name}'; nothing was \
             installed.",
            release.tag_name
        ));
    };
    let hashed = Command::new("sha256sum")
        .arg(path)
        .output()
        .map_err(|e| format!("Failed to run sha256sum, so nothing was installed: {}", e))?;
    let actual = String::from_utf8_lossy(&hashed.stdout)
        .split_whitespace()
        .next()
        .unwrap_or_default()
        // sha256sum starts the line with a backslash when it had to escape the file name.
        .trim_start_matches('\\')
        .to_ascii_lowercase();
    if !hashed.status.success() || actual != expected {
        return Err(format!(
            "Checksum mismatch for '{asset_name}': {CHECKSUM_ASSET} says {expected}, the \
             download is '{actual}'. Nothing was installed."
        ));
    }
    println!("Checksum verified ({CHECKSUM_ASSET}).");
    Ok(())
}

/// The directory a release is downloaded and unpacked into, removed when dropped.
struct WorkDir(PathBuf);

impl WorkDir {
    /// Creates `<base>/<stem>-<pid>-<n>` with mode 0700 for the first `n` whose name is free.
    /// Something that is already there (another user's directory or link in a shared `/tmp`) is
    /// never used, because whoever made it could swap the binary inside.
    fn create(base: &Path, stem: &str) -> Result<Self, String> {
        let mut builder = fs::DirBuilder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            builder.mode(0o700);
        }
        for n in 0..100 {
            let path = base.join(format!("{stem}-{}-{n}", std::process::id()));
            match builder.create(&path) {
                Ok(()) => return Ok(WorkDir(path)),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
                Err(e) => return Err(format!("Failed to create tmp dir: {}", e)),
            }
        }
        Err(format!(
            "Failed to create tmp dir: no free name for '{stem}' in '{}'",
            base.display()
        ))
    }
}

impl Drop for WorkDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Downloads and installs the specified release binary and updates extensions.
///
/// `headless` is `update --headless`. When it runs without a terminal (the login entry) nobody
/// is there to be asked about a log-out, so a changed helper is announced instead (#87).
/// `reinstall` is false when the run is only meant to bring the program up to `release`.
///
/// Only one upgrade runs at a time (#91): a second one ends at once, with success when
/// `headless` (the other run is doing its work) and with an error otherwise.
pub fn perform_upgrade(
    release: &GitHubRelease,
    headless: bool,
    reinstall: bool,
) -> Result<(), String> {
    let asset_name = asset_name_for(env!("SPAWN_AT_TARGET"));
    let asset_name = asset_name.as_str();
    let asset = release
        .assets
        .iter()
        .find(|a| a.name == asset_name)
        .ok_or_else(|| {
            format!(
                "Release {} is missing pre-built binary asset '{}'",
                release.tag_name, asset_name
            )
        })?;

    // Taken before anything is downloaded and held until the new binary is in place.
    let lock_path = upgrade_lock_path(std::env::var_os("XDG_STATE_HOME"), std::env::var_os("HOME"));
    let lock = match lock_upgrade(lock_path.as_deref()) {
        UpgradeLock::Free(lock) => lock,
        UpgradeLock::Busy if headless => {
            println!("Nothing done: {UPGRADE_BUSY}.");
            return Ok(());
        }
        UpgradeLock::Busy => {
            return Err(format!("{UPGRADE_BUSY}; try again when it has finished."));
        }
    };

    let current_exe = install_target(
        std::env::current_exe().map_err(|e| format!("Failed to locate current binary: {}", e))?,
    );
    // Another run may have finished between this run's lookup and its turn at the lock.
    let installed = crate::platform::upgrade::query_version(
        &current_exe,
        crate::platform::upgrade::VERSION_TIMEOUT,
    )
    .and_then(|out| crate::platform::upgrade::parse_version_output(&out).1);
    if already_installed(
        installed.as_ref(),
        parse_semver(&release.tag_name).as_ref(),
        reinstall,
    ) {
        println!(
            "spawn-at {} is already installed; nothing done.",
            release.tag_name
        );
        return Ok(());
    }

    let work = WorkDir::create(
        &std::env::temp_dir(),
        &format!("spawn-at-update-{}", release.tag_name),
    )?;
    let tmp_dir = work.0.as_path();

    let tar_path = tmp_dir.join(asset_name);

    println!("\x1b[1;36mDownloading {}\x1b[0m", release.tag_name);
    // -f: an HTTP error is a failure, not a file to unpack. A transfer that stays under
    // 1000 bytes a second for 30 s is given up, as in install.sh.
    let curl_status = Command::new("curl")
        .args(["-#", "-f", "-L", "--connect-timeout", "10"])
        .args(["--speed-time", "30", "--speed-limit", "1000"])
        .arg("-o")
        .arg(&tar_path)
        .arg(&asset.browser_download_url)
        .status()
        .map_err(|e| format!("Download failed: {}", e))?;

    if !curl_status.success() {
        return Err("Download failed with non-zero exit code".to_string());
    }

    verify_download(release, asset_name, &tar_path, tmp_dir)?;

    println!("\x1b[1;36mExtracting package...\x1b[0m");
    let tar_status = Command::new("tar")
        .arg("-xzf")
        .arg(&tar_path)
        .arg("--no-same-owner")
        .arg("-C")
        .arg(tmp_dir)
        .status()
        .map_err(|e| format!("Failed to extract package: {}", e))?;

    if !tar_status.success() {
        return Err("Failed to extract release archive".to_string());
    }

    let new_binary = tmp_dir.join("spawn-at");
    if !new_binary.exists() {
        return Err("Extracted archive did not contain 'spawn-at' executable".to_string());
    }

    // Safety: Verify that the extracted binary is a regular file within tmp_dir
    let meta = fs::symlink_metadata(&new_binary)
        .map_err(|e| format!("Failed to inspect extracted binary: {}", e))?;
    if !meta.file_type().is_file() {
        return Err("Extracted 'spawn-at' is not a regular file".to_string());
    }

    // Deploy what the desktop needs from the new binary itself (GNOME: the Shell extension)
    let hooks = crate::platform::update_hooks();
    let unpacked = hooks.after_unpack(&new_binary);
    let ask = asks_about_session(
        hooks.offers_session_action(),
        unpacked.session_action_needed,
        std::io::stdout().is_terminal(),
        headless,
    );
    // A headless run never asks, so a changed helper is announced instead.
    if headless && !ask {
        if let Some(changed) = &unpacked.changed {
            hooks.announce_logout_needed(changed);
        }
    }

    println!("Replacing binary at: {}", current_exe.display());
    replace_binary(&new_binary, &current_exe)?;

    // Removed here, not at the end of the function: the question below may log the user out.
    drop(work);

    // Update cached versions in config
    let mut cfg = Config::load_or_default();
    if release.prerelease {
        cfg.update.cached_beta_version = Some(release.tag_name.clone());
    } else {
        cfg.update.cached_stable_version = Some(release.tag_name.clone());
    }
    cfg.update.last_check_time = current_timestamp_secs();
    let _ = cfg.save();
    // Released before the question below, which can wait for an answer for ever.
    drop(lock);

    println!(
        "\x1b[1;32mSuccessfully upgraded spawn-at to {}!\x1b[0m",
        release.tag_name
    );
    // Last of all: record what is known and let session::finish() ask whether to log out or
    // reload the Shell (see `asks_about_session`), then do it (see session.rs).
    if ask {
        crate::session::record(crate::session::Pending {
            flow: crate::session::Flow::Update,
            is_wayland: hooks.session_is_wayland(),
            decision: crate::session::Decision::Ask,
        });
    }
    crate::session::finish();
    Ok(())
}

/// Whether an upgrade ends with the log-out / reload question: only where the desktop has one,
/// the session does not already run the deployed helper (#61), somebody is there to answer and
/// `--headless` was not given.
fn asks_about_session(offers: bool, needed: bool, terminal: bool, headless: bool) -> bool {
    offers && needed && terminal && !headless
}

/// Whether the candidate found by an interactive-path `update` run is saved to the config file.
/// `update --check` only looks, so it saves nothing; the silent `--check --headless` mode (see
/// [`headless_check`]) is the one that keeps the cache the update banner reads.
fn lookup_is_cached(args: &UpdateArgs) -> bool {
    !args.check
}

/// Stores `rel`'s tag as the cached beta (a pre-release) or stable version, and the time `now`.
fn cache_candidate(config: &mut Config, rel: &GitHubRelease, now: u64) {
    if rel.prerelease {
        config.update.cached_beta_version = Some(rel.tag_name.clone());
    } else {
        config.update.cached_stable_version = Some(rel.tag_name.clone());
    }
    config.update.last_check_time = now;
}

/// The silent `update --check --headless` (the login entry and the 24-hour background check):
/// stores the newest stable and the newest pre-release tag in `config` and the time `now`.
///
/// Does nothing, and does not call `fetch`, when `update.auto_check` is false. A failed `fetch`
/// changes nothing. Returns true when `config` changed and has to be saved.
fn headless_check(
    config: &mut Config,
    fetch: impl FnOnce() -> Result<Vec<GitHubRelease>, String>,
    now: u64,
) -> bool {
    if !config.update.auto_check {
        return false;
    }
    let Ok(releases) = fetch() else {
        return false;
    };
    let mut highest_stable: Option<(String, semver::Version)> = None;
    let mut highest_beta: Option<(String, semver::Version)> = None;

    for r in releases {
        if r.draft {
            continue;
        }
        if let Some(v) = parse_semver(&r.tag_name) {
            if r.prerelease {
                if highest_beta.as_ref().is_none_or(|(_, bv)| v > *bv) {
                    highest_beta = Some((r.tag_name, v));
                }
            } else if highest_stable.as_ref().is_none_or(|(_, sv)| v > *sv) {
                highest_stable = Some((r.tag_name, v));
            }
        }
    }

    if let Some((stable_tag, _)) = highest_stable {
        config.update.cached_stable_version = Some(stable_tag);
    }
    if let Some((beta_tag, _)) = highest_beta {
        config.update.cached_beta_version = Some(beta_tag);
    }
    config.update.last_check_time = now;
    true
}

/// What `update` and `update --check` say on a build that is not on a release tag (no `--force`):
/// such a build has no version to compare, so it can be neither "up to date" nor "out of date".
pub const DEV_BUILD_CANNOT_CHECK: &str = "cannot check for updates: this is a dev build, which \
     has no release version to compare. Use 'spawn-at update --force' to replace it with the \
     newest release.";

/// The release `update` would install on top of `running`, or why that question cannot be
/// answered. `Ok(None)` means "nothing newer" (or, with `force` on a dev build, "nothing to
/// compare; the caller picks the newest release"). `lookup` is given the running version as
/// `v<semver>` and is not called for a dev build.
///
/// An `Err` ends the command with exit status 1, so a script can tell "no update" (0) from
/// "could not check" (1).
fn find_candidate(
    running: Option<&semver::Version>,
    force: bool,
    lookup: impl FnOnce(&str) -> Result<Option<GitHubRelease>, String>,
) -> Result<Option<GitHubRelease>, String> {
    let Some(running) = running else {
        return if force {
            Ok(None)
        } else {
            Err(DEV_BUILD_CANNOT_CHECK.to_string())
        };
    };
    lookup(&format!("v{running}")).map_err(|e| format!("could not check for updates: {e}"))
}

/// The items of the `spawn-at update` menu.
fn update_menu_options(upgrade: bool, tag: &str, channel: &str) -> Vec<String> {
    vec![
        if upgrade {
            format!("Upgrade to {tag} now [Recommended]")
        } else {
            format!("Reinstall {tag} (Force download)")
        },
        format!("Change update channel (Currently: {channel})"),
        "Re-check GitHub for updates".to_string(),
        "Cancel".to_string(),
    ]
}

/// Executes the `spawn-at update` command with interactive TUI or headless automation.
pub fn run_update(args: UpdateArgs) -> Result<(), Box<dyn std::error::Error>> {
    let mut config = Config::load_or_default();
    let current_tag = get_current_release_tag();
    let running_semver = get_running_semver();
    let raw_channel = args.channel.as_deref().unwrap_or(&config.update.channel);
    if args
        .channel
        .as_deref()
        .is_some_and(is_deprecated_channel_alias)
    {
        println!("{}", CHANNEL_ALL_NOTICE);
    }
    let channel = normalize_channel(raw_channel);

    if args.headless && args.check {
        if headless_check(&mut config, fetch_github_releases, current_timestamp_secs()) {
            let _ = config.save();
        }
        return Ok(());
    }

    crate::ui::section("spawn-at Update Manager");
    println!("Current version: {}", current_tag);
    println!("Checking GitHub for releases (Channel: {})...", channel);

    let candidate_opt = find_candidate(running_semver.as_ref(), args.force, |running| {
        resolve_target_release(channel, Some(running))
    })?;

    if let Some(ref rel) = candidate_opt {
        if lookup_is_cached(&args) {
            cache_candidate(&mut config, rel, current_timestamp_secs());
            let _ = config.save();
        }
    }

    if args.check {
        if let Some(ref rel) = candidate_opt {
            println!("An update is available: {} → {}", current_tag, rel.tag_name);
            if let (Some(cur_v), Some(tgt_v)) = (&running_semver, parse_semver(&rel.tag_name)) {
                if is_v01_to_v02_upgrade(cur_v, &tgt_v) {
                    println!("Note: spawn-at v0.2 CLI is not backward-compatible with v0.1 command syntax.");
                }
            }
        } else {
            println!("spawn-at is up to date ({}).", current_tag);
        }
        return Ok(());
    }

    let release_to_install = if let Some(rel) = candidate_opt {
        Some(rel)
    } else if args.force {
        match resolve_latest_release_for_channel(channel)
            .map_err(|e| format!("could not check for updates: {e}"))?
        {
            Some(rel) => Some(rel),
            None => return Err(format!("No release found for channel '{}'.", channel).into()),
        }
    } else {
        None
    };

    let release = match release_to_install {
        Some(r) => r,
        None => {
            println!("spawn-at is up to date ({}).", current_tag);
            println!("You are already running the latest version for channel '{}'. Use --force to reinstall.", channel);
            return Ok(());
        }
    };

    let rel_type = if release.prerelease {
        "Pre-release"
    } else {
        "Official Release"
    };
    println!("Selected version: {} ({})\n", release.tag_name, rel_type);

    if let (Some(cur_v), Some(tgt_v)) = (&running_semver, parse_semver(&release.tag_name)) {
        if is_v01_to_v02_upgrade(cur_v, &tgt_v) {
            println!(
                "Note: spawn-at v0.2 CLI is not backward-compatible with v0.1 command syntax.\n"
            );
        }
    }

    let has_update = running_semver
        .as_ref()
        .is_some_and(|cur| parse_semver(&release.tag_name).is_some_and(|tgt| tgt > *cur));

    // Interactive TUI Menu
    if !args.headless && std::io::stdout().is_terminal() {
        // A terminal on stdout without anything to read from: say so once, as the error the
        // failed key read would have been (exit code 1), before a menu is drawn.
        crate::ui::require_prompt().map_err(Box::<dyn std::error::Error>::from)?;
        let options = update_menu_options(has_update || args.force, &release.tag_name, channel);

        let selection = Select::new()
            .with_prompt(crate::prompts::PROMPT_UPDATE_MENU)
            .items(&options)
            .default(0)
            .interact()?;

        match selection {
            0 => {
                perform_upgrade(&release, args.headless, args.force || !has_update)
                    .map_err(Box::<dyn std::error::Error>::from)?;
            }
            1 => {
                let ch_sel = Select::new()
                    .with_prompt(crate::prompts::PROMPT_RELEASE_CHANNEL)
                    .items(crate::prompts::ITEMS_CHANNEL)
                    .default(if channel == "beta" { 1 } else { 0 })
                    .interact()?;
                let new_ch = if ch_sel == 1 { "beta" } else { "stable" };
                config.update.channel = new_ch.to_string();
                config.save().map_err(Box::<dyn std::error::Error>::from)?;
                println!(
                    "Updated channel to '{}'. Re-checking GitHub for releases...\n",
                    new_ch
                );
                return run_update(args);
            }
            2 => {
                println!("Re-checking GitHub...");
                return run_update(args);
            }
            _ => {
                println!("Update cancelled.");
            }
        }
    } else {
        // Headless execution
        if has_update || args.force {
            perform_upgrade(&release, args.headless, args.force)
                .map_err(Box::<dyn std::error::Error>::from)?;
        } else {
            println!("Already up to date. Use --force to reinstall.");
        }
    }

    Ok(())
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// A release build prints exactly `spawn-at <tag>` on one line, with the `-dirty` suffix
    /// `build.rs` adds to a modified tag build. This is the text Win11Clip's installer matches with
    /// `^spawn-at <semver>$`, so it must not gain a word, a line or a trailing newline.
    #[test]
    fn test_release_version_text_is_unchanged() {
        assert_eq!(
            version_display(Some("0.2.3"), "0.2.3", "v0.2.3", "abc1234"),
            "spawn-at 0.2.3"
        );
        assert_eq!(
            version_display(Some("0.2.4-beta.1-dirty"), "0.2.4", "v0.2.3", "abc1234"),
            "spawn-at 0.2.4-beta.1-dirty"
        );
    }

    /// A dev build prints the crate version after `DEV BUILD` on the first line, then the three
    /// lines it always had. The first line never starts with `spawn-at ` (so Win11Clip's installer
    /// and Makefile still read "no release version" from it), and the commit line keeps the text
    /// the `spawn-at-verify` preflight looks for.
    #[test]
    fn test_dev_version_text_has_the_crate_version_and_keeps_the_old_lines() {
        let text = version_display(None, "0.2.4", "v0.2.3", "00d0da4");
        assert_eq!(
            text,
            "DEV BUILD 0.2.4\nlast release was v0.2.3\n\
             -----------------------------------------------------------------\n\
             Previous Commit ID: 00d0da4"
        );
        let first = text.lines().next().unwrap();
        assert!(first.starts_with("DEV BUILD "), "{first}");
        assert!(!first.starts_with("spawn-at "), "{first}");
        assert_eq!(text.lines().count(), 4);
        assert!(text.lines().any(|l| l == "Previous Commit ID: 00d0da4"));
        // spawn-at's own reader of its older copies (`install` over an existing binary).
        let (shown, version) = crate::platform::upgrade::parse_version_output(&text);
        assert_eq!((shown.as_str(), version), ("dev build", None));
    }

    /// The text this build prints is one of the two forms, with this crate's version in the dev
    /// form.
    #[test]
    fn test_this_builds_version_text_matches_its_form() {
        let text = get_version_display();
        match option_env!("SPAWN_AT_VERSION") {
            Some(tag) => assert_eq!(text, format!("spawn-at {tag}")),
            None => assert!(
                text.starts_with(&format!("DEV BUILD {}\n", env!("CARGO_PKG_VERSION"))),
                "{text}"
            ),
        }
    }

    /// Only a 64-digit hash on the line that names exactly the asset counts; the `*` of binary
    /// mode and upper case are accepted.
    #[test]
    fn test_expected_sha256() {
        let hash = "0123456789abcdef".repeat(4);
        let upper = hash.to_uppercase();
        let name = "spawn-at-x.tar.gz";
        for text in [
            format!("{hash}  {name}\n"),
            format!("{hash} *{name}\r\n"),
            format!("abc  other\n{upper}  {name}"),
        ] {
            assert_eq!(expected_sha256(&text, name), Some(hash.clone()), "{text}");
        }
        for text in [
            String::new(),
            format!("{hash}  {name}.sig\n"),
            format!("{hash}  sub/{name}\n"),
            format!("{}  {name}\n", &hash[1..]),
            format!("{}g  {name}\n", &hash[1..]),
            "<html>Not Found</html>\n".to_string(),
        ] {
            assert_eq!(expected_sha256(&text, name), None, "{text}");
        }
    }

    /// The lock file is in the state directory; a relative or unset `XDG_STATE_HOME` falls back
    /// to `~/.local/state`.
    #[test]
    fn test_upgrade_lock_path() {
        let path = |xdg: Option<&str>, home: Option<&str>| {
            upgrade_lock_path(xdg.map(OsString::from), home.map(OsString::from))
        };
        let lock = |base: &str| Some(PathBuf::from(base).join("spawn-at/update.lock"));
        assert_eq!(path(Some("/s"), Some("/h")), lock("/s"));
        assert_eq!(path(None, Some("/h")), lock("/h/.local/state"));
        assert_eq!(path(Some("rel"), Some("/h")), lock("/h/.local/state"));
        assert_eq!(path(None, Some("")), None);
        assert_eq!(path(None, None), None);
    }

    /// A second lock on the same file is refused until the first is dropped; a path that cannot
    /// be opened does not stop an upgrade.
    #[test]
    fn test_lock_upgrade_is_exclusive() {
        let dir = std::env::temp_dir().join(format!("spawn-at-lock-{}", std::process::id()));
        let path = dir.join("spawn-at/update.lock");
        let held = lock_upgrade(Some(&path));
        assert!(matches!(held, UpgradeLock::Free(Some(_))));
        assert!(matches!(lock_upgrade(Some(&path)), UpgradeLock::Busy));
        drop(held);
        assert!(matches!(
            lock_upgrade(Some(&path)),
            UpgradeLock::Free(Some(_))
        ));
        let below_a_file = path.join("x");
        assert!(matches!(
            lock_upgrade(Some(&below_a_file)),
            UpgradeLock::Free(None)
        ));
        assert!(matches!(lock_upgrade(None), UpgradeLock::Free(None)));
        let _ = fs::remove_dir_all(&dir);
    }

    /// A directory or link that is already there is left alone (its file survives and nothing is
    /// written through the link); the new directory is empty, mode 0700 and gone after the drop.
    #[test]
    fn test_work_dir_never_reuses_what_is_there() {
        use std::os::unix::fs::PermissionsExt;
        let base = std::env::temp_dir().join(format!("spawn-at-work-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(base.join("victim")).unwrap();
        let name = |n| base.join(format!("w-{}-{n}", std::process::id()));
        fs::create_dir(name(0)).unwrap();
        fs::write(name(0).join("spawn-at"), "planted").unwrap();
        std::os::unix::fs::symlink(base.join("victim"), name(1)).unwrap();

        let work = WorkDir::create(&base, "w").unwrap();
        assert_eq!(work.0, name(2));
        assert_eq!(fs::read_dir(&work.0).unwrap().count(), 0);
        let mode = fs::metadata(&work.0).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o700);
        drop(work);
        assert!(!name(2).exists());
        assert!(name(0).join("spawn-at").exists());
        assert_eq!(fs::read_dir(base.join("victim")).unwrap().count(), 0);
        let _ = fs::remove_dir_all(&base);
    }

    /// Only Linux's " (deleted)" ending is taken off the running program's path.
    #[test]
    fn test_install_target_strips_the_deleted_mark() {
        for (given, expected) in [
            ("/a/spawn-at", "/a/spawn-at"),
            ("/a/spawn-at (deleted)", "/a/spawn-at"),
            ("/a/(deleted)/spawn-at", "/a/(deleted)/spawn-at"),
        ] {
            assert_eq!(install_target(given.into()), PathBuf::from(expected));
        }
    }

    /// A run that lost the race skips when the installed version is the wanted one or newer;
    /// `--force`, "Reinstall" and an unknown version still install.
    #[test]
    fn test_already_installed() {
        let v = |s| semver::Version::parse(s).unwrap();
        let (old, new) = (v("0.2.4"), v("0.3.0"));
        assert!(already_installed(Some(&new), Some(&new), false));
        assert!(already_installed(Some(&new), Some(&old), false));
        assert!(!already_installed(Some(&old), Some(&new), false));
        assert!(!already_installed(Some(&new), Some(&new), true));
        assert!(!already_installed(None, Some(&new), false));
        assert!(!already_installed(Some(&new), None, false));
    }

    /// The new binary arrives in one rename with mode 0755 and nothing is left beside it; when
    /// the source cannot be read the old file stays as it was.
    #[test]
    fn test_replace_binary_is_one_rename_and_keeps_the_old_file_on_failure() {
        use std::os::unix::fs::{MetadataExt, PermissionsExt};
        let dir = std::env::temp_dir().join(format!("spawn-at-replace-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("bin")).unwrap();
        let (new, target) = (dir.join("new"), dir.join("bin/spawn-at"));
        fs::write(&new, "new program").unwrap();
        fs::write(&target, "old program").unwrap();
        let old_inode = fs::metadata(&target).unwrap().ino();

        assert!(replace_binary(&dir.join("missing"), &target).is_err());
        assert_eq!(fs::read_to_string(&target).unwrap(), "old program");

        replace_binary(&new, &target).unwrap();
        assert_eq!(fs::read_to_string(&target).unwrap(), "new program");
        let meta = fs::metadata(&target).unwrap();
        assert_eq!(meta.permissions().mode() & 0o777, 0o755);
        assert_ne!(meta.ino(), old_inode, "the old file was written into");
        assert_eq!(fs::read_dir(dir.join("bin")).unwrap().count(), 1);
        let _ = fs::remove_dir_all(&dir);
    }

    /// The log-out question needs all four: nothing to do (#61), no terminal, `--headless` or a
    /// desktop without the action each end the run without it.
    #[test]
    fn test_asks_about_session_only_when_needed_and_answerable() {
        assert!(asks_about_session(true, true, true, false));
        assert!(!asks_about_session(true, false, true, false));
        assert!(!asks_about_session(true, true, false, false));
        assert!(!asks_about_session(true, true, true, true));
        assert!(!asks_about_session(false, true, true, false));
    }

    /// A failed lookup is an error that names the cause, not "nothing newer" (#52).
    #[test]
    fn test_failed_lookup_is_an_error() {
        let running = parse_semver("0.2.4").unwrap();
        for force in [false, true] {
            let got = find_candidate(Some(&running), force, |v| {
                assert_eq!(v, "v0.2.4");
                Err("curl: (6) Could not resolve host".to_string())
            });
            assert_eq!(
                got.unwrap_err(),
                "could not check for updates: curl: (6) Could not resolve host"
            );
        }
    }

    /// A lookup that works passes its answer on, both "nothing newer" and a candidate.
    #[test]
    fn test_working_lookup_passes_through() {
        let running = parse_semver("0.2.4").unwrap();
        assert!(find_candidate(Some(&running), false, |_| Ok(None))
            .unwrap()
            .is_none());
        let got = find_candidate(Some(&running), false, |_| {
            Ok(Some(mock_release("v0.2.5", false, false)))
        });
        assert_eq!(got.unwrap().unwrap().tag_name, "v0.2.5");
    }

    /// A dev build is told it cannot be checked, without asking GitHub; `--force` goes on.
    #[test]
    fn test_dev_build_cannot_check_unless_forced() {
        let never = |_: &str| -> Result<Option<GitHubRelease>, String> {
            panic!("a dev build must not look anything up here")
        };
        assert_eq!(
            find_candidate(None, false, never).unwrap_err(),
            DEV_BUILD_CANNOT_CHECK
        );
        assert!(find_candidate(None, true, never).unwrap().is_none());
    }

    /// The update menu and its prompt fit on one 70-column line even with a long pre-release tag
    /// and channel name, and no item ends with ':'.
    #[test]
    fn test_update_menu_items_fit_the_prompt_limits() {
        for upgrade in [true, false] {
            let options = update_menu_options(upgrade, "v10.20.30-beta.40", "stable");
            let items: Vec<&str> = options.iter().map(String::as_str).collect();
            crate::prompts::check(crate::prompts::PROMPT_UPDATE_MENU, &items).unwrap();
        }
    }

    pub fn mock_release(tag: &str, prerelease: bool, draft: bool) -> GitHubRelease {
        GitHubRelease {
            tag_name: tag.to_string(),
            prerelease,
            draft,
            assets: vec![],
        }
    }

    /// `update --check` saves nothing to the config file; `update` and `update --headless`, which
    /// may go on to install, still record the candidate they found.
    #[test]
    fn test_check_does_not_cache_the_lookup() {
        let check = UpdateArgs {
            check: true,
            ..Default::default()
        };
        assert!(!lookup_is_cached(&check));
        assert!(lookup_is_cached(&UpdateArgs::default()));
        let headless = UpdateArgs {
            headless: true,
            ..Default::default()
        };
        assert!(lookup_is_cached(&headless));
    }

    /// A pre-release goes to the beta slot only, a release to the stable slot only.
    #[test]
    fn test_cache_candidate_picks_the_slot_by_prerelease() {
        let mut cfg = Config::default();
        cache_candidate(&mut cfg, &mock_release("v0.2.1-beta.1", true, false), 7);
        assert_eq!(
            cfg.update.cached_beta_version.as_deref(),
            Some("v0.2.1-beta.1")
        );
        assert!(cfg.update.cached_stable_version.is_none());
        cache_candidate(&mut cfg, &mock_release("v0.2.1", false, false), 8);
        assert_eq!(cfg.update.cached_stable_version.as_deref(), Some("v0.2.1"));
        assert_eq!(cfg.update.last_check_time, 8);
    }

    /// With `auto_check = false` the login entry's `update --check --headless` must not even ask
    /// GitHub (`fetch` is not called) and must leave the cache and the check time as they were.
    #[test]
    fn test_headless_check_honours_auto_check_false() {
        let mut cfg = Config::default();
        cfg.update.auto_check = false;
        cfg.update.cached_stable_version = Some("v0.1.0".to_string());
        let changed = headless_check(
            &mut cfg,
            || panic!("fetch must not run when auto_check is false"),
            1000,
        );
        assert!(!changed);
        assert_eq!(cfg.update.last_check_time, 0);
        assert_eq!(cfg.update.cached_stable_version.as_deref(), Some("v0.1.0"));
        assert!(cfg.update.cached_beta_version.is_none());
    }

    /// With `auto_check = true` it stores the newest stable and newest pre-release tag (drafts
    /// and non-semver tags skipped) and the time; a failed lookup changes nothing.
    #[test]
    fn test_headless_check_caches_newest_tags_when_enabled() {
        let mut cfg = Config::default();
        let releases = vec![
            mock_release("v0.2.0", false, false),
            mock_release("v0.3.0", false, true),
            mock_release("v0.2.1-beta.1", true, false),
            mock_release("v0.2.1-beta.2", true, false),
            mock_release("nightly", false, false),
        ];
        assert!(headless_check(&mut cfg, || Ok(releases), 1000));
        assert_eq!(cfg.update.cached_stable_version.as_deref(), Some("v0.2.0"));
        assert_eq!(
            cfg.update.cached_beta_version.as_deref(),
            Some("v0.2.1-beta.2")
        );
        assert_eq!(cfg.update.last_check_time, 1000);

        let mut cfg = Config::default();
        assert!(!headless_check(
            &mut cfg,
            || Err("offline".to_string()),
            1000
        ));
        assert_eq!(cfg.update.last_check_time, 0);
    }

    #[test]
    fn test_stable_channel_remote_only_older_stable() {
        let releases = vec![mock_release("v0.1.0", false, false)];
        let cand = find_update_candidate(&releases, "stable", Some("0.2.0"));
        assert!(cand.is_none());
    }

    #[test]
    fn test_stable_channel_running_beta_remote_stable() {
        let releases = vec![mock_release("v0.2.0", false, false)];
        let cand = find_update_candidate(&releases, "stable", Some("0.2.0-beta.1"));
        assert!(cand.is_some());
        assert_eq!(cand.unwrap().0.tag_name, "v0.2.0");
    }

    #[test]
    fn test_stable_channel_remote_prerelease_only() {
        let releases = vec![mock_release("v0.3.0-beta.1", true, false)];
        let cand = find_update_candidate(&releases, "stable", Some("0.2.0"));
        assert!(cand.is_none());
    }

    #[test]
    fn test_beta_channel_running_beta_remote_newer_beta() {
        let releases = vec![mock_release("v0.2.0-beta.2", true, false)];
        let cand = find_update_candidate(&releases, "beta", Some("0.2.0-beta.1"));
        assert!(cand.is_some());
        assert_eq!(cand.unwrap().0.tag_name, "v0.2.0-beta.2");
    }

    #[test]
    fn test_beta_channel_remote_older_published_later_by_date() {
        // Remote has 0.1.1 published later by date (first entry in list)
        let releases = vec![
            mock_release("v0.1.1", false, false),
            mock_release("v0.1.0", false, false),
        ];
        let cand = find_update_candidate(&releases, "beta", Some("0.2.0-beta.1"));
        assert!(
            cand.is_none(),
            "0.1.1 is older than 0.2.0-beta.1, must not be offered"
        );
    }

    #[test]
    fn test_draft_releases_ignored_on_both_channels() {
        let releases = vec![
            mock_release("v0.3.0", false, true),
            mock_release("v0.3.0-beta.1", true, true),
        ];
        assert!(find_update_candidate(&releases, "stable", Some("0.2.0")).is_none());
        assert!(find_update_candidate(&releases, "beta", Some("0.2.0")).is_none());
    }

    #[test]
    fn test_non_semver_tags_ignored() {
        let releases = vec![
            mock_release("pre-cleanup-beta", false, false),
            mock_release("nightly-build", true, false),
        ];
        assert!(find_update_candidate(&releases, "stable", Some("0.1.0")).is_none());
        assert!(find_update_candidate(&releases, "beta", Some("0.1.0")).is_none());
    }

    #[test]
    fn test_dev_label_build_no_banner() {
        let releases = vec![
            mock_release("v0.2.0", false, false),
            mock_release("v0.3.0-beta.1", true, false),
        ];
        assert!(find_update_candidate(&releases, "stable", None).is_none());
        assert!(find_update_candidate(&releases, "beta", None).is_none());
        assert!(find_update_candidate(&releases, "stable", Some("dev")).is_none());
        assert!(find_update_candidate(&releases, "beta", Some("dev-commit")).is_none());
    }

    #[test]
    fn test_missing_or_invalid_channel_defaults_to_stable() {
        let releases = vec![
            mock_release("v0.3.0-beta.1", true, false),
            mock_release("v0.2.0", false, false),
        ];
        // With invalid channel, defaults to stable -> ignores prerelease v0.3.0-beta.1, offers v0.2.0
        let cand = find_update_candidate(&releases, "unknown_channel", Some("0.1.0"));
        assert!(cand.is_some());
        assert_eq!(cand.unwrap().0.tag_name, "v0.2.0");

        let cand_empty = find_update_candidate(&releases, "", Some("0.1.0"));
        assert!(cand_empty.is_some());
        assert_eq!(cand_empty.unwrap().0.tag_name, "v0.2.0");
    }

    #[test]
    fn test_spawn_at_update_refuses_to_select_version_banner_would_not_offer() {
        let releases = vec![
            mock_release("v0.1.0", false, false),
            mock_release("v0.3.0-beta.1", true, false),
        ];
        // On stable channel with running 0.2.0, banner offers nothing
        let banner_cand = find_update_candidate(&releases, "stable", Some("0.2.0"));
        assert!(banner_cand.is_none());

        // Update candidate resolution must also offer nothing
        let update_cand = find_update_candidate(&releases, "stable", Some("0.2.0"));
        assert!(update_cand.is_none());
    }

    #[test]
    fn test_v01_to_v02_compatibility_note() {
        let v01 = parse_semver("0.1.0").unwrap();
        let v02 = parse_semver("0.2.0").unwrap();
        let v02_beta = parse_semver("0.2.0-beta.1").unwrap();
        let v03 = parse_semver("0.3.0").unwrap();

        assert!(is_v01_to_v02_upgrade(&v01, &v02));
        assert!(is_v01_to_v02_upgrade(&v01, &v02_beta));
        assert!(!is_v01_to_v02_upgrade(&v02_beta, &v02));
        assert!(!is_v01_to_v02_upgrade(&v02, &v03));
    }

    #[test]
    fn test_boxed_notice_rendering() {
        render_boxed_notice("v0.1.0", "v0.2.0");
    }

    #[test]
    fn test_banner_snapshot_color_on() {
        let banner = format_update_banner(
            "0.2.0-beta.1",
            "0.2.0",
            ColorCapability::TrueColor,
            true,
            Some(80),
        );

        // Exact escape sequences:
        // Yellow border: \x1b[33m
        assert!(banner.contains("\x1b[33m╭"), "Top left yellow corner");
        assert!(banner.contains("╮\x1b[0m"), "Top right yellow corner reset");
        assert!(banner.contains("\x1b[33m╰"), "Bottom left yellow corner");
        assert!(
            banner.contains("╯\x1b[0m"),
            "Bottom right yellow corner reset"
        );

        // Old version dim: \x1b[2m
        assert!(
            banner.contains("\x1b[2m0.2.0-beta.1\x1b[0m"),
            "Old version dim"
        );

        // Plain arrow: ' → ' (without escape surrounding it)
        assert!(
            banner.contains("\x1b[0m → \x1b[32m"),
            "Plain arrow between dim and green"
        );

        // New version green: \x1b[32m
        assert!(banner.contains("\x1b[32m0.2.0\x1b[0m"), "New version green");

        // Command cyan: \x1b[36m
        assert!(
            banner.contains("\x1b[36mspawn-at update\x1b[0m"),
            "Command cyan"
        );

        // Verify every line has identical visible width
        let lines: Vec<&str> = banner.lines().collect();
        assert!(lines.len() >= 5);
        let expected_w = visible_width(lines[0]);
        for line in &lines {
            assert_eq!(
                visible_width(line),
                expected_w,
                "Line visible width mismatch: {:?}",
                line
            );
        }
    }

    #[test]
    fn test_banner_snapshot_color_off() {
        let banner = format_update_banner(
            "0.2.0-beta.1",
            "0.2.0",
            ColorCapability::Disabled,
            true,
            Some(80),
        );

        // No ANSI escape codes
        assert!(
            !banner.contains("\x1b"),
            "Color off must contain no ANSI escapes"
        );

        // UTF-8 box characters present
        assert!(banner.contains('╭'));
        assert!(banner.contains('╮'));
        assert!(banner.contains('╰'));
        assert!(banner.contains('╯'));
        assert!(banner.contains('│'));
        assert!(banner.contains('─'));
        assert!(banner.contains("Update available  0.2.0-beta.1 → 0.2.0"));
        assert!(banner.contains("Run  spawn-at update  to update"));

        // All lines equal visible width
        let lines: Vec<&str> = banner.lines().collect();
        let expected_w = visible_width(lines[0]);
        for line in &lines {
            assert_eq!(visible_width(line), expected_w);
        }
    }

    #[test]
    fn test_banner_snapshot_ascii_color_off() {
        let banner = format_update_banner(
            "0.2.0-beta.1",
            "0.2.0",
            ColorCapability::Disabled,
            false,
            Some(80),
        );

        // No ANSI escapes
        assert!(!banner.contains("\x1b"));

        // ASCII border characters
        assert!(banner.contains('+'));
        assert!(banner.contains('-'));
        assert!(banner.contains('|'));
        assert!(banner.contains("->"));
        assert!(banner.contains("Update available  0.2.0-beta.1 -> 0.2.0"));
        assert!(banner.contains("Run  spawn-at update  to update"));

        let lines: Vec<&str> = banner.lines().collect();
        let expected_w = visible_width(lines[0]);
        for line in &lines {
            assert_eq!(visible_width(line), expected_w);
        }
    }

    #[test]
    fn test_banner_with_compat_note_color_on() {
        let banner =
            format_update_banner("0.1.0", "0.2.0", ColorCapability::TrueColor, true, Some(80));
        // Orange compatibility note in TrueColor: \x1b[38;2;255;140;0m
        assert!(banner.contains(
            "\x1b[38;2;255;140;0mNote: The v0.2 CLI is not compatible with v0.1 commands\x1b[0m"
        ));

        let lines: Vec<&str> = banner.lines().collect();
        let expected_w = visible_width(lines[0]);
        for line in &lines {
            assert_eq!(visible_width(line), expected_w);
        }

        // Test 256-color fallback
        let banner_256 =
            format_update_banner("0.1.0", "0.2.0", ColorCapability::Color256, true, Some(80));
        assert!(banner_256.contains(
            "\x1b[38;5;208mNote: The v0.2 CLI is not compatible with v0.1 commands\x1b[0m"
        ));

        // Test 16-color fallback
        let banner_basic =
            format_update_banner("0.1.0", "0.2.0", ColorCapability::Basic, true, Some(80));
        assert!(banner_basic
            .contains("\x1b[33mNote: The v0.2 CLI is not compatible with v0.1 commands\x1b[0m"));
    }

    #[test]
    fn test_banner_width_different_version_string_lengths() {
        let version_pairs = [
            ("0.1.0", "0.2.0"),
            ("0.2.0-beta.1", "0.2.0-beta.2"),
            ("0.2.0-alpha.10.build.456", "0.2.0-beta.11.build.789"),
            ("v1.0.0", "v2.0.0-rc.1"),
        ];

        for (cur, lat) in version_pairs {
            for cap in [
                ColorCapability::Disabled,
                ColorCapability::Basic,
                ColorCapability::Color256,
                ColorCapability::TrueColor,
            ] {
                for utf8 in [true, false] {
                    let banner = format_update_banner(cur, lat, cap, utf8, Some(100));
                    let lines: Vec<&str> = banner.lines().collect();
                    assert!(lines.len() >= 5);
                    let expected_w = visible_width(lines[0]);
                    for (idx, line) in lines.iter().enumerate() {
                        assert_eq!(
                            visible_width(line),
                            expected_w,
                            "Width mismatch on line {} for versions ({}, {}), cap: {:?}, utf8: {}\nBanner:\n{}",
                            idx, cur, lat, cap, utf8, banner
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn test_banner_narrow_terminal_fallback() {
        // Box is around 40-50 chars wide. A terminal width of 30 should trigger plain fallback.
        let fallback = format_update_banner(
            "0.2.0-beta.1",
            "0.2.0",
            ColorCapability::TrueColor,
            true,
            Some(30),
        );
        assert!(!fallback.contains('╭'), "Should not contain box characters");
        assert!(!fallback.contains('│'), "Should not contain box characters");
        assert!(fallback
            .contains("Update available: \x1b[2m0.2.0-beta.1\x1b[0m → \x1b[32m0.2.0\x1b[0m"));
        assert!(fallback.contains("Run \x1b[36mspawn-at update\x1b[0m to update"));

        // Disabled color narrow terminal
        let fallback_plain = format_update_banner(
            "0.2.0-beta.1",
            "0.2.0",
            ColorCapability::Disabled,
            true,
            Some(30),
        );
        assert!(!fallback_plain.contains("\x1b"));
        assert!(fallback_plain.contains("Update available: 0.2.0-beta.1 → 0.2.0"));
        assert!(fallback_plain.contains("Run 'spawn-at update' to update"));
    }

    #[test]
    fn test_not_a_tty_suppresses_banner() {
        assert!(!should_render_update_notice(false, true, true));
        assert!(!should_render_update_notice(true, false, true));
        assert!(!should_render_update_notice(false, false, true));
        assert!(!should_render_update_notice(true, true, false));
        assert!(should_render_update_notice(true, true, true));
    }

    /// SemVer order of the project's own tags: 0.1.0 < 0.2.0-alpha < 0.2.0-beta.1 < 0.2.0-beta.2 < 0.2.0.
    /// A leading `v` and surrounding spaces are ignored; "alpha" sorts before "beta" and a
    /// pre-release sorts before the release it leads to.
    #[test]
    fn test_beta1_ordering_against_the_neighbouring_tags() {
        let v = |s: &str| parse_semver(s).unwrap();
        assert!(v("0.1.0") < v("0.2.0-beta.1"));
        assert!(v("v0.2.0-alpha") < v("0.2.0-beta.1"));
        assert!(v("0.2.0-beta.1") < v("v0.2.0-beta.2"));
        assert!(v("0.2.0-beta.1") < v(" v0.2.0 "));
        assert!(
            parse_semver("pre-cleanup-beta").is_none(),
            "a non-version tag is not a version"
        );
    }

    /// Running 0.2.0-beta.1 on the beta channel: 0.1.0 and 0.2.0-alpha are older and never
    /// offered; 0.2.0-beta.2 and the final 0.2.0 are newer, and the highest wins.
    #[test]
    fn test_beta1_candidates_on_the_beta_channel() {
        let run = Some("0.2.0-beta.1");
        let old = [
            mock_release("v0.1.0", false, false),
            mock_release("v0.2.0-alpha", true, false),
        ];
        assert!(find_update_candidate(&old, "beta", run).is_none());
        let b2 = [mock_release("v0.2.0-beta.2", true, false)];
        assert_eq!(
            find_update_candidate(&b2, "beta", run).unwrap().0.tag_name,
            "v0.2.0-beta.2"
        );
        let fin = [mock_release("v0.2.0", false, false)];
        assert_eq!(
            find_update_candidate(&fin, "beta", run).unwrap().0.tag_name,
            "v0.2.0"
        );
        let all = [
            mock_release("v0.2.0", false, false),
            mock_release("v0.2.0-beta.2", true, false),
            mock_release("v0.1.0", false, false),
            mock_release("v0.2.0-alpha", true, false),
        ];
        assert_eq!(
            find_update_candidate(&all, "beta", run).unwrap().0.tag_name,
            "v0.2.0"
        );
    }

    /// The same running version on the stable channel: a pre-release (0.2.0-beta.2) is not
    /// offered, the final 0.2.0 is; and 0.1.x to 0.2.x is the only upgrade flagged as a jump.
    #[test]
    fn test_beta1_candidates_on_the_stable_channel() {
        let run = Some("0.2.0-beta.1");
        let b2 = [mock_release("v0.2.0-beta.2", true, false)];
        assert!(find_update_candidate(&b2, "stable", run).is_none());
        let fin = [
            mock_release("v0.2.0-beta.2", true, false),
            mock_release("v0.2.0", false, false),
        ];
        assert_eq!(
            find_update_candidate(&fin, "stable", run)
                .unwrap()
                .0
                .tag_name,
            "v0.2.0"
        );
        let cur = parse_semver("0.2.0-beta.1").unwrap();
        assert!(!is_v01_to_v02_upgrade(
            &cur,
            &parse_semver("0.2.0").unwrap()
        ));
        assert!(is_v01_to_v02_upgrade(&parse_semver("0.1.0").unwrap(), &cur));
    }

    fn channel_releases() -> Vec<GitHubRelease> {
        vec![
            mock_release("v0.3.0-beta.1", true, false),
            mock_release("v0.2.0", false, false),
        ]
    }

    /// A config file written by 0.2.0-alpha (`channel = "all"`) is read as beta: the newest
    /// pre-release is offered, not the older stable one.
    #[test]
    fn test_all_in_a_config_file_offers_prereleases() {
        let cfg: crate::config::Config = toml::from_str("[update]\nchannel = \"all\"\n").unwrap();
        assert_eq!(cfg.update.channel, "all");
        assert_eq!(normalize_channel(&cfg.update.channel), "beta");
        let releases = channel_releases();
        let cand = find_update_candidate(&releases, &cfg.update.channel, Some("0.1.0"));
        assert_eq!(cand.unwrap().0.tag_name, "v0.3.0-beta.1");
    }

    #[test]
    fn test_beta_offers_prereleases_and_stable_does_not() {
        let releases = channel_releases();
        let beta = find_update_candidate(&releases, "beta", Some("0.1.0"));
        assert_eq!(beta.unwrap().0.tag_name, "v0.3.0-beta.1");
        let all = find_update_candidate(&releases, "all", Some("0.1.0"));
        assert_eq!(all.unwrap().0.tag_name, "v0.3.0-beta.1");
        let stable = find_update_candidate(&releases, "stable", Some("0.1.0"));
        assert_eq!(stable.unwrap().0.tag_name, "v0.2.0");
    }

    /// `install --update-channel all` writes `beta`; `beta` and `stable` are written as given;
    /// no argument writes `stable`; an unknown value falls back to `stable` here (the install
    /// command line rejects unknown values before this is reached, see the cli tests).
    #[test]
    fn test_install_writes_only_stable_or_beta() {
        assert_eq!(channel_to_write(Some("all")), "beta");
        assert_eq!(channel_to_write(Some("ALL")), "beta");
        assert_eq!(channel_to_write(Some("beta")), "beta");
        assert_eq!(channel_to_write(Some("stable")), "stable");
        assert_eq!(channel_to_write(None), "stable");
        assert_eq!(channel_to_write(Some("nightly")), "stable");
    }

    #[test]
    fn test_only_all_is_a_deprecated_alias() {
        assert!(is_deprecated_channel_alias("all"));
        assert!(is_deprecated_channel_alias(" All "));
        assert!(!is_deprecated_channel_alias("beta"));
        assert!(!is_deprecated_channel_alias("stable"));
        assert!(!is_deprecated_channel_alias("nightly"));
    }
}
