# CLI-UPDATER-BATCH-02: findings

Labels: MEASURED = run on this machine; READ = read from code or an issue; GUESS = not tested.

## Running list

| Step | State |
| :-- | :-- |
| Tests on a release build (tagged checkout, also with `--release`) | done |
| #92: title matching and the 4 s wait, code and rig | done |
| Docs site build and pages | pages written; build to do |
| `release.yml` dry run, no tag | to do |
| TEST_LOG entry, experiments page, evidence index row, tracker, PR text | to do |

## Bugs found in this run

1. `crates/spawn-at-verify/tests/fixture_test.rs` looked for the fixture in `target/debug`, so 4
   tests failed with any other target directory, and would fail under `cargo test --release`
   without an earlier debug build. Fixed (`ade5df4`).
2. #92, title matching. READ: the extension claims windows by startup id, class and app id, never
   by title. The CLI, when no window came, took any old window whose title *contained* the command
   for the app's "reused" window, so the terminal running `spawn-at` was named. Fixed (`c3246d4`).
3. #92, the 4 s wait. READ: the claim wait and the fallback poll each last
   `spawn.window_timeout_ms` (2 s). Fixed for single-window apps (`5e54b5d`, `eb06b3a`).

## Tests on a release build

`release.yml` runs `cargo test` on a tag checkout. There `build.rs` sets `SPAWN_AT_VERSION`, and the
updater behaves differently from a dev build. To get that without a tag in the repository,
`scratch/tagged-test.sh` copies HEAD into a new git repository with no remote, tags it `v0.2.4`
there, and runs the tests in the copy.

MEASURED (`data/release-build-tests.txt`), HEAD `5e54b5d`: debug profile (as `release.yml`) 1410
passed, 0 failed, 5 ignored; `--release` profile the same. The built binary prints `spawn-at 0.2.4`.
The first run, on `71fef35`, had the 4 fixture failures of bug 1 and no other failure.

## #92: the rig

`scratch/rig92/` (on this laptop, not committed) starts `gnome-shell --headless --no-x11` under
`dbus-run-session` with an empty environment, its own `HOME`, runtime directory and settings in a
`/tmp/w11c-sandbox` directory, and a copy of `assets/gnome/modern`. The clients are our own GTK4
apps in `gjs`: a popup with one window, an app that opens a new window on every run after a chosen
delay, and a window with a chosen title. "Before" is a release build of `71fef35`, "after" of the
branch with the fixes. GNOME Shell 46.0, 1920x1080, one monitor. The live session was not used.

MEASURED (`data/rig92-runs.tsv`, `data/rig92-messages.txt`):

| Case | Before | After |
| :-- | :-- | :-- |
| A: a window titled `harsh@rig: spawn-at spawn rig-none`; run `rig-none`, which opens nothing | 3 of 3 report that window as reused | 0 of 3; "did not appear within 2s" |
| B: popup whose desktop file has `SingleMainWindow=true`, run again while open | 4051 ms (4021 to 4067), 10 of 10 reused | 2224 ms (2220 to 2230), 10 of 10 reused |
| B: the same popup without that line | not run | 4058 ms (1 run) |
| B: popup closed, then run | not run | placed, 400x300 top right, 177 ms (1 run) |
| C: app without the line, new window after 0.5, 2.5 and 3.5 s while one is open | 3 of 3 placed 500x350 bottom right | 3 of 3 placed the same (`data/rig92-later-windows.txt`) |

Load while measuring: 1.0 to 3.2 (1 min), 19 `claude` processes, queue set to quiet. The times are
almost all fixed timeouts.

The private Shell stayed up, with no crash-like line and no `JS ERROR` in its log.

The first try of case B took 4 s on the fixed build too (`data/rig92-first-attempt.txt`). Cause: the
test client's second process did not exit, because GApplication keeps it until the first one
releases the command line. With `done()` in the client it exits in 40 ms.

## Choices

**Title rule: an old window needs class, app id or an exact title.** A title equal to the name is
kept, so an app whose class differs from its command but titles itself by name is still found. The
cost: an old window that matches only by a longer title is now reported as "did not appear" instead
of "reused"; exit status and placement are unchanged. New windows are matched as before, title
substring included. Undo: revert `c3246d4`.

**The short wait is only for apps that declare one window.** The first version (`5e54b5d`) shortened
it for any program that exited with status 0 while a window of it was open. `code folder` and a
file opened in a running office suite do that too and open the window later (GUESS about their
timing), and the placement would have been withdrawn. The desktop-entry keys `SingleMainWindow` and
`X-GNOME-SingleWindow` are the standard way to say "one window". The first claim wait stays, so the
popup rerun takes 2 s, not 0. Undo: revert `eb06b3a` for the wider rule, or `eb06b3a` and `5e54b5d`
for no short wait.

**Win11Clip does not declare it.** READ: `/usr/share/applications/win11clip.desktop` on this laptop
has neither key, so its popup rerun still takes 4 s. Adding `SingleMainWindow=true` there (in the
Win11Clip repository) would give 2 s. Not changed by this run.

## Already done before this run

The two docs items of #92 need no change: no page cites a line number of `src/update.rs` or
`src/main.rs` any more, and neither `docs/release-notes/0.2.4.md` nor the GitHub release text of
`v0.2.4` says the workflow has not run.

## Not run

- The popup case with the real Win11Clip, and whether its second process exits.
- The legacy extension, XWayland and X11 clients, other GNOME versions.
- A real login session.
