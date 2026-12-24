//! `spawn-at update` run as the built binary against a stand-in `curl`.
//!
//! Nothing here can reach GitHub or the machine's own files: the child gets an empty environment,
//! a `PATH` that holds only the stand-in programs of the test, and `HOME`, the config file and the
//! state directory inside a temporary directory.

#![cfg(target_os = "linux")]

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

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
