# WINDOW-STATE-LEAK-01: the extension never forgot a closed window

Branch `fix/window-state-leak`, based on `main` `0305097`. Run 2026-12-17, about 01:15 to 01:46 IST.
Read `findings.md` first: verdict, tables, MEASURED / READ / GUESS.

## Why this run exists

The owner's gnome-shell had grown to 2.1 GB after 4.5 days and stalled for about 1 s every 11 s.
A review of the enabled extensions found that spawn-at's per-window record (`_windowStates`) was
never deleted. This run fixes that and records the tests.

## Setup, in one table

| Item | Value |
| :-- | :-- |
| Machine | the owner's laptop, Ubuntu 24.04, kernel 7.0.0-44-generic, Intel Meteor Lake |
| Shell | GNOME Shell 46.0, mutter 46.2, Wayland, fractional scaling on |
| Live gnome-shell | pid 6197 (new log-in at about 01:05 IST); not restarted by this run |
| Deployed extension | before: `fix/x11-texture-gate` tree (`extension.js` sha256 `8b176b…`); after 01:51 IST: `fix/window-state-leak-on-gate` (`413a9ee…`), backup kept (see findings) |
| Branch | `fix/window-state-leak`: `301e1ab` fix, `d000600` tests |
| Worktree | a separate git worktree; the main checkout was not touched |
| Node tests | `node --test tests/*.js` with `tests/gi_loader.js` stand-ins |
| Rust checks | `cargo test --locked -p spawn-at -p spawn-at-core -p xtask`, `cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings` |

## Files

| File | What it holds |
| :-- | :-- |
| `findings.md` | the verdict, the change, the tests, what is not known |
| `data/node-window-state-leak-test.txt` | output of the 14 new tests |
| `data/node-all-tests.txt` | output of the whole node suite on the branch |
| `data/node-baseline-main.txt` | node counts on `main` `0305097`, for comparison |
| `data/cargo-test-fmt-clippy.txt` | filtered cargo test, fmt and clippy output |
| `data/shell-growth-before-fix.tsv` | the shell logger's samples before the fix, every 270 s |
| `data/sha256.txt` | sha256 of both changed files and the deployed `extension.js` |
| `data/branch-commits.txt`, `data/branch-diffstat.txt` | the commits and the size of the change |

## Not changed

No `spawn-at install` or `uninstall`, no restart of gnome-shell, nothing pushed or merged. One live
file was replaced at the owner's word (01:51 IST), with a backup; see `findings.md`, "Installed".
