# CLI-UPDATER-BATCH-01: findings

Labels: MEASURED = run on this machine; READ = read from code or an issue; GUESS = not tested.

## Not done (the run hit its usage limit at about 11:25 IST on 2026-12-24)

Added later on 2026-12-24: the follow-up run did the five items below and the rest of #92. See
`../cli-updater-batch-02/findings.md`.

- The new tests have not run on a release build. `release.yml` runs `cargo test` on a tag
  checkout, so do this before the next release.
- The docs site was not built (`cargo xtask docs-site`).
- No entry in `docs/TEST_LOG.md`, no experiments page, no row in `docs/evidence/INDEX.md`.
- The dry run of `release.yml` on GitHub was not started.
- No section in the project tracker.

Full CI on `2f72fc6` passed (`data/final-ci.txt`): Rust 1406 passed, 0 failed, 5 ignored (baseline
1380); node 293 passed (baseline 290); fmt, clippy and the release build clean.

## Running list

| Issue | State |
| :-- | :-- |
| #52 update exits 0 when the lookup fails | done |
| #61 asks to log out after saying none is needed | done |
| #62 `latest_cached_version` stuck | done |
| #92 uninstall menu defaults to Remove | menu done; matching and 4 s wait not done |
| #54 spawn focus flags ignored | done (deprecated) |
| #91 concurrent updates race | done |
| #53 no checksum check | done (no release has the file yet) |

## #52: exit status of update

READ: `run_update` printed `Error checking updates: ...` and returned `Ok(())`, so the process
exited 0. A dev build found no candidate and printed `spawn-at is up to date (dev).` with status 0.

Changed: a failed lookup and a dev build (without `--force`) now exit 1 with a message that says
which. A dev build no longer asks GitHub for that answer. `--force` with no release for the channel
exits 1. The API calls got `--connect-timeout 10 --max-time 60`; before, they had no limit.

MEASURED: 3 new unit tests (`find_candidate`) and 3 tests of the built binary against a stand-in
`curl` (`tests/update_cli_test.rs`) pass. `spawn-at` 491 unit tests, all other binaries unchanged.

**Choice: status 1, not a new code.** The issue asked to decide together with the v0.3.0 exit-code
table. No such table was found in the repository, `scratch/`, the archive or the issues (searched
2026-12-24), so the table on the docs site ("Environment and exit codes") is now that table: 0 the
command knows its answer and did what you asked, 1 it could not, 2 bad arguments. `spawn` with no
window and a state command whose state was not reached still exit 0 and are listed there as 0.3.0
candidates. Undo: revert the `fix(update): exit 1 ...` commit.

**Choice: the silent `--check --headless` keeps status 0.** It reports neither answer, and an
existing test pins that it ends quietly offline. Undo: return an error from `headless_check` when
the fetch fails.

## #61: the log-out question after "No log-out needed"

READ: the update runs the new binary as `install --skip-bin --headless`. That child compares the
files, the extension state and the Shell's start time and printed `No log-out needed`. The parent
then recorded the question whenever the desktop was GNOME and stdout was a terminal. The question
was unconditional (the issue had not checked this).

Changed: `logout::after_update` applies the same facts in the parent. It asks when the install step
changed a file, or when the files on disk are not the ones the Shell loaded, or when that cannot be
read. A run that changed nothing still asks if an earlier update is waiting for a log-out.

Also found and fixed here:

- `update --headless` in a terminal asked the question, although `--headless` says it never prompts.
- The exit status of the `install` child was ignored, so a failed extension step was silent.

Found and not changed: on X11 the child `install` reloads the Shell itself (the reload flag
defaults to true), and the parent may then ask to reload again. Changing it means passing a flag to
the new binary and was not tested on X11, so it is left for a decision.

MEASURED: 4 new unit tests (3 in `logout.rs`, 1 in `update.rs`); `spawn-at` 495 unit tests pass.
Not run: a real GNOME session. The facts are injected in the tests.

Undo: revert the `fix(update): ask about a log-out only ...` commit.

## #62: `latest_cached_version` stuck at v0.1.0

READ: the key is written by no current code. It is read only when neither `cached_stable_version`
nor `cached_beta_version` is set (and, for the stable channel, when there is no stable one).
`Config::save` wrote back whatever it had loaded, so the value stayed. It could not cause a wrong
update answer: `update` asks GitHub and does not read the cache, and the banner only shows a cached
tag that is newer than the running version.

Changed: saving removes the key once a current cache key holds a tag.

**Choice: remove, not keep in step.** Config keys are on the "must not change" list. The key is
still accepted and read, so no old file stops working; only a stale copy is no longer written back.
A 0.1 binary reading the file afterwards would have no cached tag until its next check. Undo:
revert the `fix(config): drop the stale ...` commit.

MEASURED: 1 new test; `spawn-at` 496 unit tests pass.

## #92: the uninstall menu

READ: the rows quoted in the issue, `Keep spawn-at (Recommended if used by other tools)`,
`Remove spawn-at` and `Really remove spawn-at?`, are not in this repository. They are in Win11Clip's
`scripts/uninstall.sh`, which on 2026-12-24 (commit `510798c` of its `feat/clipsync-ignore-next`
checkout) starts on Keep and discards keys typed earlier before drawing the menu (added in
`8b1ad62`, 2026-10-21). Which version was seen on the two laptops is not known. Nothing was changed
in Win11Clip.

READ: spawn-at's own `uninstall` asks `Do you want to remove the global 'spawn-at' executable?`
and its cursor started on `Remove from your user directory`.

**Choice: change spawn-at's menu too.** Keep is now the first row and the default. Undo: revert the
`fix(uninstall): start the binary menu on Keep` commit.

**Choice: `Delete the extension files?` still defaults to Yes.** The issue is about the menu, and
deleting those files is what uninstalling the extension means; `install` writes them again. To
change it, set `.default(false)` in `gnome/deploy.rs` (`uninstall`).

Not done, left for a rig run: the title-matching and the 4 s wait items of #92 (they need a live
or private GNOME Shell to reproduce).

MEASURED: 1 new test; `spawn-at` 497 unit tests pass. The menu was not drawn in a real terminal,
because `uninstall` acts on the live session.

## #54: the focus flags on `spawn`

READ: `spawn` parsed `--focus`, `--no-focus` and `--defocus` and never read them. It builds its
placement batch with `FocusIntent::Exclusive`. Only the Sway and X11 drivers read that value; the
GNOME driver ignores it, and the extension decides focus by itself.

**Choice: deprecate, not implement.** Mapping the flags to `FocusIntent` would be unit-testable,
but on GNOME, the main desktop, it would still do nothing, and making it work means changing the
extension and checking it on a live Shell, which this run must not do. The flags are now hidden
from `spawn --help`, still parse, and print a warning. Undo: revert the
`fix(spawn): deprecate ...` commit. To implement later: map the flags to `FocusIntent` in
`src/commands/spawn.rs`, make the GNOME extension read it, and test on a private Shell.

Also changed: the "Did you mean" suggestion list for a mistyped `spawn` option no longer offers
the three flags.

MEASURED: 1 new test, 1 characterization test renamed, 1 help snapshot test updated; `spawn-at`
498 unit tests pass. `spawn --help` mentions focus 0 times; `transform --help` still lists the
three flags.

## #91: two updates at the same time

MEASURED before the fix (`data/91-before-fix.txt`): a new test starts `update --force --headless`
against a stand-in release, and starts a second one while the first is in its install step. Both
downloaded and installed. The second one printed
`Replacing binary at: .../spawn-at.old (deleted)` and wrote the new program there. The issue had
not predicted that: the first run had renamed the running file, so `current_exe()` gave the second
run a path that did not exist.

Changed:

- A lock file (`<state dir>/spawn-at/update.lock`) is held from before the download until the new
  binary is in place. It is released before the log-out question.
- A run that gets the lock late asks the installed binary for its version and stops if there is
  nothing to do.
- The binary is copied beside the old one and renamed over it.
- Linux's ` (deleted)` ending is taken off the running program's path.
- The marker's temporary file has the process id in its name.

**Choice: the second headless run exits 0, a second run by hand exits 1.** The issue asked for a
quiet exit; a login job should not show as failed. By hand, nothing was done, so it is a failure
by the #52 table. Undo: change the two arms of the lock match in `perform_upgrade`.

**Choice: a lock instead of create-new for the marker.** The marker can exist with an older
fingerprint, so create-new would block the next real notice. The upgrade lock already covers the
one caller. Undo: none needed; to add create-new later, change `needs_logout::announce`.

**Choice: a lock that cannot be taken is a warning, not an error.** An unwritable state directory
should not stop updates. Undo: return an error from that arm of `lock_upgrade`.

**Choice: `rust-version = "1.89"` in `Cargo.toml`.** `File::try_lock` needs it. Undo: use
`libc::flock` instead and drop the line.

MEASURED after: the overlap test passed 11 of 11 runs (one full run of the suite and 10 repeats);
6 new tests (5 unit, 1 end to end); `spawn-at` 503 unit tests pass.
Not run: a real GitHub release, a real login, a system-scope (`/usr/local/bin`) replacement.
Not covered: `install.sh` or `spawn-at install` running at the same time as an update.

## Found on the way: the download directory in `/tmp`

READ: `update` used `/tmp/spawn-at-update-<tag>-<pid>`, removed it (which fails for another user's
directory), then used `create_dir_all` (which accepts one that exists) and ignored a failing
`chmod`. Another local user could create the directory first and replace the unpacked binary
before it was run and installed. Not tried with a second user account. No issue was filed for it.

**Choice: fix it in this batch.** It is small and sits in the same function. The directory is now
created with mode 0700 under a free name, and removed on every exit. Undo: revert the
`fix(update): download into a new directory` commit.

MEASURED: 1 new unit test (a planted directory and a planted link are both skipped); the overlap
test checks that nothing is left in `TMPDIR`; `spawn-at` 504 unit tests pass.

## #53: no checksum check

READ: `update` and `install.sh` installed whatever the download gave. The release workflow uploaded
only the archive.

Changed: the workflow writes `SHA256SUMS` from the packaged archive and uploads both. `update` and
`install.sh` check the archive against it before unpacking. `update` now also fails on an HTTP
error (`curl -f`); before, the error page was saved as the archive.

**Choice: a release without `SHA256SUMS` is a warning.** Every release up to 0.2.4 has none, so a
hard failure would block `install.sh` for the current release the moment this is merged. Once a
release with the file is out, a later version could refuse releases without it. Undo of the whole
feature: revert the three commits (`feat(update): verify ...`, `ci(release): publish ...`,
`fix(install): verify ...`).

**Choice: anything else short of a match stops.** If the release has the file and it cannot be
fetched, does not name the archive, or `sha256sum` cannot run, nothing is installed.

**Choice: the `sha256sum` program, not a new crate.** The updater already runs `curl` and `tar`.
Undo: replace the call in `verify_download` with the `sha2` crate.

What it does not do: the list comes from the same release as the archive. It finds a damaged or
swapped download. It does not protect against someone who can change the release. There is no
signature. GitHub's API also reports a `digest` per asset, which was not used.

MEASURED: 1 unit test, 4 end-to-end updater tests, 1 xtask pin test, 3 node tests of `install.sh`.
The two shell steps of the workflow were run as written in a throwaway directory
(`data/53-workflow-steps.txt`). Not run: a real release.

One existing test changed: the stand-in `curl` in `tests/install_unsupported_test.js` answered
every address with the archive; it now answers 404 for `SHA256SUMS`, as a release up to 0.2.4 does.

## Before and after

MEASURED (`data/before-on-base.txt`): the new test files run against the sources of the base commit
`9aa9458` fail 10 of 11: 7 of 8 in `tests/update_cli_test.rs` (the one that passes checks behavior
that was meant to stay) and 3 of 3 in `tests/install_checksum_test.js`. On the branch all 11 pass.
