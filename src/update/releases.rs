//! Asking GitHub for releases, the types of its answer, and the once-a-day background check.

use super::*;
use crate::config::{current_timestamp_secs, Config};
use serde::Deserialize;
use std::process::Command;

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
