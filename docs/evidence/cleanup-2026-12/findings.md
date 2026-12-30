# Cleanup run, 2026-12-30

## What it means for you

Nothing should look or work differently. The command line help is the same, byte for byte. No
extension file was changed. There is no changelog entry.

## The numbers

MEASURED, `data/test-counts-baseline.txt` and `data/test-counts-final.txt`. One machine: old laptop,
Ubuntu 26.04.1, in a temporary home folder on a private D-Bus session with no display.

| Check | Before (`adc23bc`) | After (`0bc9894`) |
| :-- | :-- | :-- |
| `spawn-at`, `spawn-at-core`, `xtask` tests | 772 passed, 0 failed | 771 passed, 0 failed |
| `spawn-at-verify` tests | 639 passed, 0 failed, 5 ignored | 639 passed, 0 failed, 5 ignored |
| Node tests | 305 passed, 0 failed | 305 passed, 0 failed |
| `fmt`, `clippy` | passed | passed |

The one test fewer is `test_macos_windows_stubs`. It only checked two text strings that nothing
else read, and both were removed with it.

The documentation site built on `0bc9894` with Node 24.22.0: 117 pages, no broken internal link.

## What was removed

READ: each item was checked by searching every file for its name, and by compiling the test tool
with its library made private so the compiler reports what nothing reaches.

- Two narrow views of the backend trait, `WindowControl` and `ReadySignal`, that nothing asked for.
- Path strings for macOS and Windows that only their own test read.
- In the test tool: four functions with no caller, one option field nothing read, and a list of 146
  lines of proposed test cases that no test used.
- Two shell scripts that only ran one `cargo xtask` command, and one unused import.

The code search tool's own "dead code" report listed nothing. All of the above was found by hand.

## What moved

- The tests of eight large files went into their own `tests.rs` next to each file.
- `update.rs` became five files, `diagnostics.rs` three and the test tool's `owned.rs` five.
- Each split was checked by comparing the sorted lines of the old file with the new ones. The only
  differences were imports, module lines, file headers, visibility words and line wrapping.

## One mistake of mine, fixed

Three tests read the program's own source to stop certain text appearing outside one file. They skip
test code by cutting each file at the line `#[cfg(test)]`. A `tests.rs` file has no such line, so one
of them read test code as program code and failed. I had checked those moves with `clippy` and test
names only, not a test run. The guard now skips `tests.rs` files, inside the commit that moved them.

A second guard read only `update.rs`. After the split it now reads all five update files.

## Left alone on purpose

The test tool's library also repeats some names at a second, shorter path (`pub use`). The compiler
reports many of these as unused by the tool itself, but its tests are a separate program that may
use them. They are paths, not code, so they were not trimmed one by one.

Files changed by open pull requests #111 and #115 were not touched. `src/commands/spawn.rs` is still
1986 lines for that reason. The two `extension.js` files are over 1700 lines each; splitting them
needs a real GNOME Shell to test, and open branches change them.

## Needs a decision (each would change behaviour, so none was done)

1. The test tool has a "limit for a whole test case" that nothing applies. My pick: remove it. The
   comment now says it is not applied.
2. The message for a window that never appeared (`WindowNeverMapped`) is built only by tests, so no
   user sees it. My pick: remove it.
3. `run_unminimize` has no caller. An earlier decision kept it. Unchanged.
4. `move_window` and `move_resize_window` on the backend trait have no caller outside tests. My
   pick: remove after pull requests #112 and #120, which change the same driver.
5. Some tests of the test tool's screen call functions the screen itself no longer uses
   (`record_verdict`, `process_queue_step`, `run_selected`, `run_all_pending`). My pick: point the
   tests at the functions the screen does use, then remove the old ones.
6. `tests/install_unsupported_test.js` leaves 14 folders in `/tmp` on every run. My pick: delete
   them at the end of each test.
7. Unused: the `Gio` import in the modern `extension.js` and `Key::about` in `settings.rs`. Both
   files belong to open pull requests.

## Waiting for the owner

- Seventeen draft pull requests are open. Merging or closing them is yours.
- `data/merged-branches.txt` lists branches that could be deleted. Keep `archive/x11-experiments`.
- `scratch/` in the main checkout is 484 MB; 406 MB of it is raw data of two flash runs
  (`xflash02`, `xflash03`). `data/scratch-folder.txt` has the list.
- A file `mem-pid.txt` (22 bytes, 2026-12-26) sits untracked in the main checkout. This run did not
  make it and did not touch it.

## Open pull requests after this branch

MEASURED, `data/open-pr-conflicts.txt`. Pull requests #112, #113, #116, #118 and #120 would newly
conflict in one file, `docs/CODE_LAYOUT.md`: both sides add table rows. Keep both sets of rows. The
other 12 get no new conflict. This was checked for text conflicts only; no merged tree was compiled.

## The audit list for spawn-at

| Item | State |
| :-- | :-- |
| 1. README still described the old rule | The `wait.cap_ms` wording is fixed; the rest already described v0.2.5 |
| 2. Move the backend tutorial and coordinate model to the site | Done |
| 3. Add `docs/README.md` | Not done: a new file there needs an edit in `docs_mirror.rs`, which open pull requests change. A section in `CONTRIBUTING.md` says the same |
| 4. One rule for experiments | Already in `CLAUDE.md` |
| 5. Review the draft pull requests | Yours |
| 6. Delete merged branches | Listed, not deleted |
| 7. Split the four large files | `diagnostics.rs` and `update.rs` split, `commands/mod.rs` is 489 lines once its tests moved out, `spawn.rs` left |

## Not run

- Anything on a real desktop: no install, no GNOME Shell, no extension, no X11 or Sway.
- The five ignored tests (four need a display, one needs a private Sway).
- Builds for Windows and macOS on this laptop. The `check-other-os` check of pull request #122
  built them and passed on `12d36c0` (MEASURED by GitHub, not on this laptop).
- Other GNOME versions.

## Not sure

- Something could reach a removed item in a way a name search misses. The compiler would reject a
  direct call, so this is only a risk for text used by a script outside the repository.
- One test run of the update module and two of the Node tests were run outside the temporary home
  folder. They use temporary folders of their own.

## Corrections

- 2026-12-30: the README said the 250 ms default for `wait.cap_ms` started "from this release". It
  started in v0.2.0.
- 2026-12-30: the Troubleshooting page pointed at line 888 of `src/commands/mod.rs` for an error
  text. That line was test code. It now names the two files that print the error.
- 2026-12-30: the code layout page had no row for many tracked files. They are added.
