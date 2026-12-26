//! `truth-rig`: the laptop side of the flash truth rig. See `docs/DESIGN_FLASH_TRUTH_RIG.md`.
//!
//! The library it uses is unix only (`#![cfg(unix)]` in `src/lib.rs`), so off unix this binary
//! only says so, as `spawn-at-verify` does.

#[cfg(unix)]
#[path = "truth-rig/cli.rs"]
mod cli;

#[cfg(unix)]
fn main() -> std::process::ExitCode {
    cli::main()
}

/// Off unix the library is empty; say so instead of failing to compile.
#[cfg(not(unix))]
fn main() {
    eprintln!("truth-rig needs a unix system (it drives adb and a GNOME session)");
    std::process::exit(1);
}
