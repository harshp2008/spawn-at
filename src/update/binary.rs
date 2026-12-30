//! Replacing the installed program safely: the asset name of this target, the upgrade lock, the
//! one-rename swap, the checksum check and the temporary work directory.

use super::*;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

/// The name of the release asset for a build target: `spawn-at-<target triple>.tar.gz`, for
/// example `spawn-at-x86_64-unknown-linux-gnu.tar.gz` (the only one released so far).
pub fn asset_name_for(target: &str) -> String {
    format!("spawn-at-{target}.tar.gz")
}

/// What the second of two overlapping `update --headless` runs prints before it exits 0.
pub const UPGRADE_BUSY: &str = "another spawn-at update is already running";

/// Where the upgrade lock lives: `$XDG_STATE_HOME/spawn-at/update.lock`, or under
/// `$HOME/.local/state` when that variable is unset or relative. `None` without either.
pub(super) fn upgrade_lock_path(
    xdg_state_home: Option<OsString>,
    home: Option<OsString>,
) -> Option<PathBuf> {
    let base = match xdg_state_home.map(PathBuf::from) {
        Some(p) if p.is_absolute() => p,
        _ => PathBuf::from(home.filter(|h| !h.is_empty())?).join(".local/state"),
    };
    Some(base.join("spawn-at").join("update.lock"))
}

/// The answer of [`lock_upgrade`].
pub(super) enum UpgradeLock {
    /// Go on. The lock is held until the file is dropped; `None` when none could be taken.
    Free(Option<fs::File>),
    /// Another process holds it.
    Busy,
}

/// Takes an exclusive lock on the file at `path` without waiting. A lock that cannot be taken for
/// any other reason is a warning and the upgrade goes on: the binary is still replaced in one
/// rename, so two runs cannot leave half a program behind.
pub(super) fn lock_upgrade(path: Option<&Path>) -> UpgradeLock {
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
pub(super) fn install_target(exe: PathBuf) -> PathBuf {
    match exe.to_str().and_then(|s| s.strip_suffix(" (deleted)")) {
        Some(path) => PathBuf::from(path),
        None => exe,
    }
}

/// True when there is nothing left to do: the file at the install path already is `target` or
/// newer and the run was not asked to install it again. An unknown version never counts.
pub(super) fn already_installed(
    installed: Option<&semver::Version>,
    target: Option<&semver::Version>,
    reinstall: bool,
) -> bool {
    !reinstall && matches!((installed, target), (Some(have), Some(want)) if have >= want)
}

/// Puts a copy of `new_binary` (mode 0755) at `target` in one rename from a file beside it, so
/// `target` is a whole executable at every moment. On failure `target` is left as it was.
pub(super) fn replace_binary(new_binary: &Path, target: &Path) -> Result<(), String> {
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
pub(super) fn expected_sha256(sums: &str, name: &str) -> Option<String> {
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
pub(super) fn verify_download(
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
pub(super) struct WorkDir(pub(super) PathBuf);

impl WorkDir {
    /// Creates `<base>/<stem>-<pid>-<n>` with mode 0700 for the first `n` whose name is free.
    /// Something that is already there (another user's directory or link in a shared `/tmp`) is
    /// never used, because whoever made it could swap the binary inside.
    pub(super) fn create(base: &Path, stem: &str) -> Result<Self, String> {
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
