//! `spawn-at update` run as the built binary against a stand-in `curl`.
//!
//! Nothing here can reach GitHub or the machine's own files: the child gets an empty environment,
//! a `PATH` that holds only the stand-in programs of the test, and `HOME`, the config file and the
//! state directory inside a temporary directory.

#![cfg(target_os = "linux")]

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// A temporary directory of this test, removed when dropped.
struct Sandbox(PathBuf);

impl Sandbox {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "spawn-at-update-test-{}-{name}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("bin")).unwrap();
        Sandbox(dir)
    }

    fn path(&self, rel: &str) -> PathBuf {
        self.0.join(rel)
    }

    /// Writes `bin/curl`: it records each call in `curl.log`, then runs `body`.
    fn fake_curl(&self, body: &str) {
        let log = self.path("curl.log");
        script(
            &self.path("bin/curl"),
            &format!("echo \"$@\" >> '{}'\n{body}", log.display()),
        );
    }

    fn curl_calls(&self) -> usize {
        std::fs::read_to_string(self.path("curl.log")).map_or(0, |t| t.lines().count())
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_spawn-at"));
        cmd.args(args)
            .env_clear()
            .env("PATH", self.path("bin"))
            .env("HOME", &self.0)
            .env("XDG_STATE_HOME", self.path("state"))
            .env("SPAWN_AT_CONFIG", self.path("config.toml"));
        cmd
    }

    fn run(&self, args: &[&str]) -> Output {
        self.command(args).output().unwrap()
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn script(path: &Path, body: &str) {
    std::fs::write(path, format!("#!/bin/sh\n{body}\n")).unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

fn text(o: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    )
}

/// `true` when the test binary was built on a release tag. Such a build looks releases up; a
/// dev build refuses to compare without asking (#52).
const RELEASE_BUILD: bool = option_env!("SPAWN_AT_VERSION").is_some();

/// `update --check` and `update` exit 1 when the answer is unknown: a release build whose lookup
/// fails, or a dev build. Neither says "up to date".
#[test]
fn test_check_exits_1_when_it_cannot_check() {
    let sb = Sandbox::new("cannot-check");
    sb.fake_curl("echo 'curl: (6) Could not resolve host' >&2; exit 6");
    for args in [
        &["update", "--check"][..],
        &["update"][..],
        &["update", "--headless"][..],
    ] {
        let o = sb.run(args);
        let t = text(&o);
        assert_eq!(o.status.code(), Some(1), "{args:?}: {t}");
        assert!(!t.contains("up to date"), "{args:?}: {t}");
        if RELEASE_BUILD {
            assert!(t.contains("could not check for updates"), "{args:?}: {t}");
            assert!(t.contains("Could not resolve host"), "{args:?}: {t}");
        } else {
            assert!(t.contains("this is a dev build"), "{args:?}: {t}");
        }
    }
    if !RELEASE_BUILD {
        assert_eq!(sb.curl_calls(), 0, "a dev build asked GitHub");
    }
}

/// `update --force` with a failing lookup also exits 1 and names the cause, on any build.
#[test]
fn test_force_exits_1_when_the_lookup_fails() {
    let sb = Sandbox::new("force-lookup-fails");
    sb.fake_curl("echo 'curl: (6) Could not resolve host' >&2; exit 6");
    let o = sb.run(&["update", "--force", "--headless"]);
    let t = text(&o);
    assert_eq!(o.status.code(), Some(1), "{t}");
    assert!(t.contains("could not check for updates"), "{t}");
    assert!(t.contains("Could not resolve host"), "{t}");
}

/// The silent `--check --headless` of the login entry still exits 0 and prints nothing when the
/// lookup fails: it only refreshes the cache and reports neither "update" nor "no update".
#[test]
fn test_silent_check_stays_quiet_when_the_lookup_fails() {
    let sb = Sandbox::new("silent-check");
    sb.fake_curl("exit 6");
    let o = sb.run(&["update", "--check", "--headless"]);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o));
    assert_eq!(text(&o), "");
    assert_eq!(sb.curl_calls(), 1);
    assert!(!sb.path("config.toml").exists(), "a failed check saved");
}

/// Starts `cmd`, waiting out "text file busy" (os error 26): another test thread may still hold
/// the write handle of the program just copied, between its fork and its exec.
fn spawn_copied(cmd: &mut Command) -> std::process::Child {
    for _ in 0..200 {
        match cmd.spawn() {
            Err(e) if e.raw_os_error() == Some(26) => std::thread::sleep(Duration::from_millis(10)),
            other => return other.unwrap(),
        }
    }
    panic!("the copied program stayed busy");
}

/// A sandbox holding everything one `update --force --headless` needs to install a fake release
/// v9.9.9 over a copy of the built binary, on a GNOME Wayland session with a deployed extension
/// and no notification service. The "new binary" is a shell script: its `install` step changes
/// the extension, creates `installing` and then waits for the file `go`.
struct FakeRelease {
    sb: Sandbox,
    installed: PathBuf,
    new_binary: String,
}

impl FakeRelease {
    fn new(name: &str) -> Self {
        let sb = Sandbox::new(name);
        let ext = sb.path(".local/share/gnome-shell/extensions/spawn-at@harsh.local");
        std::fs::create_dir_all(&ext).unwrap();
        std::fs::write(ext.join("extension.js"), "old").unwrap();

        let new_binary = format!(
            "#!/bin/sh\necho \"$*\" >> '{log}'\n[ \"$1\" = install ] || exit 0\n\
             echo 'get ProtocolVersion() {{ return 2; }}' > '{js}'\n: > '{installing}'\n\
             n=0\nwhile [ ! -e '{go}' ] && [ $n -lt 600 ]; do sleep 0.05; n=$((n+1)); done\n",
            log = sb.path("new-binary.log").display(),
            js = ext.join("extension.js").display(),
            installing = sb.path("installing").display(),
            go = sb.path("go").display(),
        );
        std::fs::create_dir_all(sb.path("package")).unwrap();
        script(&sb.path("package/spawn-at"), "");
        std::fs::write(sb.path("package/spawn-at"), &new_binary).unwrap();
        let asset = format!("spawn-at-{}.tar.gz", env!("SPAWN_AT_TARGET"));
        let packed = Command::new("tar")
            .arg("-czf")
            .arg(sb.path(&asset))
            .arg("-C")
            .arg(sb.path("package"))
            .arg("spawn-at")
            .status()
            .unwrap();
        assert!(packed.success());

        let release = format!(
            "{{\"tag_name\":\"v9.9.9\",\"prerelease\":false,\"draft\":false,\"assets\":\
             [{{\"name\":\"{asset}\",\"browser_download_url\":\"https://example.invalid/pkg\"}}]}}"
        );
        std::fs::write(sb.path("latest.json"), &release).unwrap();
        std::fs::write(sb.path("releases.json"), format!("[{release}]")).unwrap();
        for tool in ["tar", "gzip", "sleep", "cp", "cat", "sha256sum"] {
            let real = ["/usr/bin", "/bin"]
                .iter()
                .map(|d| Path::new(d).join(tool))
                .find(|p| p.exists())
                .unwrap_or_else(|| panic!("no {tool} on this machine"));
            std::os::unix::fs::symlink(real, sb.path("bin").join(tool)).unwrap();
        }
        sb.fake_curl(&format!(
            "out=''\nwhile [ $# -gt 0 ]; do\n  [ \"$1\" = -o ] && out=$2\n  url=$1\n  shift\ndone\n\
             case \"$url\" in\n  */releases/latest) cat '{latest}' ;;\n  */releases) cat '{all}' ;;\n\
             \x20 */pkg) cp '{package}' \"$out\" ;;\n  */sums) cp '{sums}' \"$out\" ;;\n\
             \x20 *) exit 22 ;;\nesac",
            latest = sb.path("latest.json").display(),
            all = sb.path("releases.json").display(),
            package = sb.path(&asset).display(),
            sums = sb.path("SHA256SUMS").display(),
        ));

        std::fs::create_dir_all(sb.path("install")).unwrap();
        std::fs::create_dir_all(sb.path("tmp")).unwrap();
        let installed = sb.path("install/spawn-at");
        std::fs::copy(env!("CARGO_BIN_EXE_spawn-at"), &installed).unwrap();
        FakeRelease {
            sb,
            installed,
            new_binary,
        }
    }

    /// `update --force --headless` run from the installed copy.
    fn update(&self) -> Command {
        let mut cmd = Command::new(&self.installed);
        cmd.args(["update", "--force", "--headless"])
            .env_clear()
            .env("PATH", self.sb.path("bin"))
            .env("HOME", &self.sb.0)
            .env("TMPDIR", self.sb.path("tmp"))
            .env("XDG_STATE_HOME", self.sb.path("state"))
            .env("SPAWN_AT_CONFIG", self.sb.path("config.toml"))
            .env("XDG_CURRENT_DESKTOP", "GNOME")
            .env("WAYLAND_DISPLAY", "wayland-test")
            .env(
                "DBUS_SESSION_BUS_ADDRESS",
                format!("unix:path={}", self.sb.path("no-bus").display()),
            )
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        cmd
    }
}

/// Two `update --headless` runs that overlap (#91): the second ends at once without downloading,
/// there is one install and one log-out notice, and the installed path holds a whole binary (the
/// old one or the new one) at every moment.
#[test]
fn test_two_headless_updates_install_once() {
    let release = FakeRelease::new("two-runs");
    let sb = &release.sb;
    let old_len = std::fs::metadata(&release.installed).unwrap().len();
    let new_len = release.new_binary.len() as u64;

    let done = Arc::new(AtomicBool::new(false));
    let watcher = {
        let (done, installed) = (done.clone(), release.installed.clone());
        std::thread::spawn(move || {
            let mut bad = Vec::new();
            while !done.load(Ordering::SeqCst) {
                match std::fs::metadata(&installed) {
                    Ok(m) if m.len() == old_len || m.len() == new_len => {}
                    Ok(m) => bad.push(format!("{} bytes", m.len())),
                    Err(e) => bad.push(e.to_string()),
                }
            }
            bad
        })
    };

    let mut first = spawn_copied(&mut release.update());
    let started = Instant::now();
    while !sb.path("installing").exists() {
        assert!(
            first.try_wait().unwrap().is_none() && started.elapsed() < Duration::from_secs(30),
            "the first run never reached its install step"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
    // The first run is inside its install step and stays there until `go` exists. The second
    // one must not wait for it, so it gets its own install step only if it wrongly goes on.
    let mut second = spawn_copied(&mut release.update());
    let started = Instant::now();
    while second.try_wait().unwrap().is_none() && started.elapsed() < Duration::from_secs(10) {
        std::thread::sleep(Duration::from_millis(10));
    }
    let second_ended_first = second.try_wait().unwrap().is_some();
    std::fs::write(sb.path("go"), "").unwrap();
    let second = second.wait_with_output().unwrap();
    let first = first.wait_with_output().unwrap();
    done.store(true, Ordering::SeqCst);
    let bad = watcher.join().unwrap();

    let both = format!("first:\n{}\nsecond:\n{}", text(&first), text(&second));
    assert!(second_ended_first, "the second run waited\n{both}");
    assert_eq!(first.status.code(), Some(0), "{both}");
    assert_eq!(second.status.code(), Some(0), "{both}");
    assert!(text(&second).contains("already running"), "{both}");
    let steps = std::fs::read_to_string(sb.path("new-binary.log")).unwrap();
    assert_eq!(steps.matches("install").count(), 1, "{steps}\n{both}");
    let curl = std::fs::read_to_string(sb.path("curl.log")).unwrap();
    assert_eq!(curl.matches("example.invalid/pkg").count(), 1, "{curl}");
    let notice = "spawn-at updated its GNOME extension";
    assert_eq!(both.matches(notice).count(), 1, "{both}");
    let marker = std::fs::read_to_string(sb.path("state/spawn-at/needs-logout")).unwrap();
    assert!(marker.starts_with("protocol=2\n"), "{marker}");

    assert!(bad.is_empty(), "the binary was missing or partial: {bad:?}");
    let installed = std::fs::read_to_string(&release.installed).unwrap();
    assert_eq!(installed, release.new_binary);
    let mode = std::fs::metadata(&release.installed)
        .unwrap()
        .permissions()
        .mode();
    assert_eq!(mode & 0o777, 0o755);
    for dir in ["install", "tmp"] {
        let left: Vec<_> = std::fs::read_dir(sb.path(dir))
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .filter(|n| n != "spawn-at")
            .collect();
        assert!(left.is_empty(), "left in {dir}: {left:?}");
    }
}

impl FakeRelease {
    /// Adds a `SHA256SUMS` asset to the release. `sums` is its text; `None` lists the asset but
    /// makes its download fail.
    fn publish_checksums(&self, sums: Option<&str>) {
        for file in ["latest.json", "releases.json"] {
            let path = self.sb.path(file);
            let json = std::fs::read_to_string(&path).unwrap().replace(
                "\"assets\":[",
                "\"assets\":[{\"name\":\"SHA256SUMS\",\
                 \"browser_download_url\":\"https://example.invalid/sums\"},",
            );
            std::fs::write(&path, json).unwrap();
        }
        if let Some(sums) = sums {
            std::fs::write(self.sb.path("SHA256SUMS"), sums).unwrap();
        }
    }

    /// The line `sha256sum` writes for the release archive.
    fn checksum_line(&self) -> String {
        let asset = format!("spawn-at-{}.tar.gz", env!("SPAWN_AT_TARGET"));
        let out = Command::new("sha256sum")
            .arg(&asset)
            .current_dir(&self.sb.0)
            .output()
            .unwrap();
        assert!(out.status.success());
        String::from_utf8(out.stdout).unwrap()
    }

    /// Runs the update to its end; the install step, if reached, does not wait.
    fn run_update(&self) -> Output {
        std::fs::write(self.sb.path("go"), "").unwrap();
        spawn_copied(&mut self.update()).wait_with_output().unwrap()
    }
}

/// A release whose `SHA256SUMS` matches the archive installs and says it was verified (#53).
#[test]
fn test_update_installs_when_the_checksum_matches() {
    let release = FakeRelease::new("sum-ok");
    release.publish_checksums(Some(&release.checksum_line()));
    let o = release.run_update();
    let t = text(&o);
    assert_eq!(o.status.code(), Some(0), "{t}");
    assert!(t.contains("Checksum verified"), "{t}");
    let installed = std::fs::read_to_string(&release.installed).unwrap();
    assert_eq!(installed, release.new_binary);
}

/// A wrong hash, a list without the archive, a web page in place of the list and a list that
/// cannot be downloaded all end the update with status 1 before anything from the archive runs.
#[test]
fn test_update_installs_nothing_when_the_checksum_does_not_hold() {
    let asset = format!("spawn-at-{}.tar.gz", env!("SPAWN_AT_TARGET"));
    let cases = [
        (
            "sum-wrong",
            Some(format!("{}  {asset}\n", "0".repeat(64))),
            "Checksum mismatch",
        ),
        (
            "sum-no-entry",
            Some(format!("{}  other.tar.gz\n", "0".repeat(64))),
            "has no entry for",
        ),
        (
            "sum-html",
            Some("<html>not found</html>\n".to_string()),
            "has no entry for",
        ),
        ("sum-gone", None, "Could not download SHA256SUMS"),
    ];
    for (name, sums, message) in cases {
        let release = FakeRelease::new(name);
        release.publish_checksums(sums.as_deref());
        let before = std::fs::metadata(&release.installed).unwrap().len();
        let o = release.run_update();
        let t = text(&o);
        assert_eq!(o.status.code(), Some(1), "{name}: {t}");
        assert!(t.contains(message), "{name}: {t}");
        assert!(
            !release.sb.path("new-binary.log").exists(),
            "{name}: ran it"
        );
        let after = std::fs::metadata(&release.installed).unwrap().len();
        assert_eq!(before, after, "{name}: the binary changed");
        let left = std::fs::read_dir(release.sb.path("tmp")).unwrap().count();
        assert_eq!(left, 0, "{name}: the work directory stayed");
    }
}

/// A release without `SHA256SUMS` (all releases up to 0.2.4) still installs, with a warning.
#[test]
fn test_update_warns_when_the_release_has_no_checksums() {
    let release = FakeRelease::new("sum-none");
    let o = release.run_update();
    let t = text(&o);
    assert_eq!(o.status.code(), Some(0), "{t}");
    assert!(t.contains("publishes no SHA256SUMS"), "{t}");
    let installed = std::fs::read_to_string(&release.installed).unwrap();
    assert_eq!(installed, release.new_binary);
}

/// A download that ends in an error stops the update, and `curl` is asked to fail on an HTTP
/// error, so that an error page is not unpacked as the archive.
#[test]
fn test_update_stops_when_the_download_fails() {
    let release = FakeRelease::new("download-fails");
    let asset = format!("spawn-at-{}.tar.gz", env!("SPAWN_AT_TARGET"));
    std::fs::remove_file(release.sb.path(&asset)).unwrap();
    let o = release.run_update();
    let t = text(&o);
    assert_eq!(o.status.code(), Some(1), "{t}");
    assert!(t.contains("Download failed"), "{t}");
    let curl = std::fs::read_to_string(release.sb.path("curl.log")).unwrap();
    let download = curl.lines().find(|l| l.contains("/pkg")).unwrap();
    assert!(download.split(' ').any(|a| a == "-f"), "{download}");
}
