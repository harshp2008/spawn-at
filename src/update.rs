//! # Update Manager & Release Checker
//!
//! Handles manual upgrades (`spawn-at update`), periodic 24-hour background release checks,
//! semver-based release filtering, and update notifications.

use crate::config::{current_timestamp_secs, Config};
use clap::Args;
use dialoguer::Select;
use std::fs;
use std::io::IsTerminal;
use std::process::Command;

#[macro_export]
macro_rules! update_debug {
    ($($arg:tt)*) => {
        if std::env::var("SPAWN_AT_DEBUG").map(|v| v == "1" || v == "true").unwrap_or(false) {
            eprintln!($($arg)*);
        }
    };
}

mod binary;
mod notice;
mod releases;
mod version;
pub use binary::*;
use binary::{
    already_installed, install_target, lock_upgrade, replace_binary, upgrade_lock_path,
    verify_download, UpgradeLock, WorkDir,
};
pub use notice::*;
pub use releases::*;
pub use version::*;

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
pub mod tests;
