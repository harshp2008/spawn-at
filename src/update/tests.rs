//! Tests of `spawn-at update`: version text, choosing a release, checksum, lock, swap and the
//! update notice.

use super::binary::expected_sha256;
use super::version::version_display;
use super::*;
use crate::diagnostics::ColorCapability;
use std::ffi::OsString;
use std::path::PathBuf;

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
    let banner = format_update_banner("0.1.0", "0.2.0", ColorCapability::TrueColor, true, Some(80));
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
    assert!(banner_256
        .contains("\x1b[38;5;208mNote: The v0.2 CLI is not compatible with v0.1 commands\x1b[0m"));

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
    assert!(
        fallback.contains("Update available: \x1b[2m0.2.0-beta.1\x1b[0m → \x1b[32m0.2.0\x1b[0m")
    );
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
