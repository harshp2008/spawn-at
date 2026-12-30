//! The two seams a setup session works through: asking the compositor (list, close) and
//! running a test action, with their real implementations on the `spawn-at` under test.

use super::*;
use std::path::PathBuf;
use std::process::Command;

/// What the session may ask of the compositor: list windows, close one by id. A trait so the
/// tests can use an in-memory fake; the real one runs the `spawn-at` under test.
pub trait Control: Send + Sync {
    /// The current windows. An error is an error: a failed query is never read as "no windows".
    fn windows(&self) -> Result<Vec<WindowInfo>, String>;
    /// Asks the window with this id to close; true when the command succeeded.
    fn close(&self, id: u64) -> bool;
    /// Gives the window with this id keyboard focus; true when the command succeeded. Used only
    /// to put focus back on the window that had it before the test (design 3.6).
    fn focus(&self, id: u64) -> bool;
    /// Like [`Control::focus`], with the exit code and message for the focus-return report. The
    /// default knows only success or failure.
    fn focus_detail(&self, id: u64) -> super::focus_return::FocusCommand {
        let ok = self.focus(id);
        super::focus_return::FocusCommand {
            exit_code: Some(if ok { 0 } else { 1 }),
            message: String::new(),
        }
    }
}

/// Runs one `spawn-at` action of a test. A trait so tests can answer without a binary.
pub trait ActionRunner: Send + Sync {
    /// Runs `spawn-at <args>` and returns its output; an error means it could not be run or timed out.
    fn run(
        &self,
        args: &[String],
        timeout: Duration,
    ) -> Result<crate::process::ProcessOutput, String>;
}

/// [`ActionRunner`] over the `spawn-at` binary under test, with the user's config file kept out.
pub struct CliActions {
    /// Path of the `spawn-at` binary.
    pub bin: PathBuf,
}

impl ActionRunner for CliActions {
    fn run(
        &self,
        args: &[String],
        timeout: Duration,
    ) -> Result<crate::process::ProcessOutput, String> {
        let mut cmd = Command::new(&self.bin);
        cmd.args(args);
        crate::no_config::isolate(&mut cmd);
        crate::process::execute_with_timeout(cmd, timeout)
    }
}

/// [`Control`] over the `spawn-at` binary under test.
pub struct CliControl {
    /// Path of the `spawn-at` binary.
    pub bin: PathBuf,
}

impl Control for CliControl {
    fn windows(&self) -> Result<Vec<WindowInfo>, String> {
        let mut cmd = Command::new(&self.bin);
        cmd.args(["query", "windows", "--json"]);
        crate::no_config::isolate(&mut cmd);
        let out = crate::process::execute_with_timeout(cmd, Duration::from_secs(5))
            .map_err(|e| format!("query windows: {e}"))?;
        if out.exit_code != Some(0) {
            return Err(format!(
                "query windows failed (exit {:?}): {}",
                out.exit_code,
                String::from_utf8_lossy(&out.stderr).trim()
            ));
        }
        parse_windows(&out.stdout)
    }

    fn close(&self, id: u64) -> bool {
        let mut cmd = Command::new(&self.bin);
        cmd.args(["close", "--id", &id.to_string(), "--no-wait"]);
        crate::no_config::isolate(&mut cmd);
        matches!(
            crate::process::execute_with_timeout(cmd, Duration::from_secs(5)),
            Ok(out) if out.exit_code == Some(0)
        )
    }

    fn focus(&self, id: u64) -> bool {
        self.focus_detail(id).exit_code == Some(0)
    }

    fn focus_detail(&self, id: u64) -> super::focus_return::FocusCommand {
        let mut cmd = Command::new(&self.bin);
        cmd.args(["focus", "--id", &id.to_string(), "--no-wait"]);
        crate::no_config::isolate(&mut cmd);
        match crate::process::execute_with_timeout(cmd, Duration::from_millis(1500)) {
            Ok(out) => super::focus_return::FocusCommand {
                exit_code: out.exit_code,
                message: String::from_utf8_lossy(&out.stderr)
                    .lines()
                    .find(|l| !l.trim().is_empty())
                    .unwrap_or("")
                    .trim()
                    .to_string(),
            },
            Err(e) => super::focus_return::FocusCommand {
                exit_code: None,
                message: e,
            },
        }
    }
}
