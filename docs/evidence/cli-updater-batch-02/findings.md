# CLI-UPDATER-BATCH-02: findings

Labels: MEASURED = run on this machine; READ = read from code or an issue; GUESS = not tested.

## Running list

| Step | State |
| :-- | :-- |
| Tests on a release build (tagged checkout) | done at `5e54b5d`; 4 harness failures fixed |
| Tests with `--release` | running |
| #92: title matching and the 4 s wait, code | done; rig check to do |
| Docs site build and pages | to do |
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
   `spawn.window_timeout_ms` (2 s). Fixed for single-window apps (below).
