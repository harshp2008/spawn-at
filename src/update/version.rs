//! What this build calls itself, how release versions and channels compare, and which release
//! of a list is an update.

use super::GitHubRelease;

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
pub(super) fn version_display(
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
