//! Why setting a test up failed, and the words for it.

use std::path::PathBuf;
use std::time::Duration;

/// Why a setup failed. Always an `Error` result, never a `Fail`: nothing about the product was
/// judged.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SetupError {
    /// The fixture binary is not there.
    FixtureMissing(PathBuf),
    /// The process could not be started.
    LaunchFailed(String),
    /// The process ended before its window appeared.
    ExitedEarly {
        /// Exit code, or `None` when a signal ended it.
        code: Option<i32>,
        /// What it wrote to standard error.
        stderr: String,
    },
    /// No window with the unique title within the wait limit.
    NoWindow(Duration),
    /// More than one window carries the unique title. None of them is touched.
    Ambiguous(Vec<u64>),
    /// The one window with the title belongs to another process.
    PidMismatch {
        /// The pid of the child the runner started.
        expected: u64,
        /// The pid the window list gives.
        got: u64,
    },
    /// `query windows` failed.
    QueryFailed(String),
    /// The run was interrupted (Ctrl-C, SIGTERM) while waiting.
    Interrupted,
    /// The request itself broke a rule (a flag the runner owns).
    BadRequest(String),
}

impl std::fmt::Display for SetupError {
    /// The text that follows "setup failed: " in the test result.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SetupError::FixtureMissing(p) => write!(
                f,
                "fixture binary not found at {}; run `cargo build -p spawn-at-verify --bin fixture --features fixture`",
                p.display()
            ),
            SetupError::LaunchFailed(e) => write!(f, "could not start the fixture: {e}"),
            SetupError::ExitedEarly { code, stderr } => write!(
                f,
                "the fixture exited (code {code:?}) before its window appeared: {}",
                stderr.trim()
            ),
            SetupError::NoWindow(d) => write!(
                f,
                "no window with the fixture's unique title appeared within {} ms",
                d.as_millis()
            ),
            SetupError::Ambiguous(ids) => write!(
                f,
                "ambiguous: windows {ids:?} all carry the fixture's unique title; none of them was touched"
            ),
            SetupError::PidMismatch { expected, got } => write!(
                f,
                "the window with the fixture's unique title belongs to pid {got}, not to the fixture the runner started (pid {expected}); it was not touched"
            ),
            SetupError::QueryFailed(e) => write!(f, "{e}"),
            SetupError::Interrupted => write!(f, "interrupted"),
            SetupError::BadRequest(e) => write!(f, "{e}"),
        }
    }
}
