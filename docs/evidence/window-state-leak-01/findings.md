# WINDOW-STATE-LEAK-01: findings

Labels: **MEASURED** = run on the owner's machine in this session and the output is in `data/`.
**READ** = read in the code or a file, not run. **GUESS** = reasoning, not checked.

## Verdict

The extension kept one record per window it ever saw and never removed it. The branch
`fix/window-state-leak` removes the record when the window closes, in both extension copies. The
unit tests pass. Whether this was the main cause of the owner's gnome-shell growth (2.1 GB after
4.5 days) is **not measured**: the fixed extension has not been loaded in a live session.

## What was wrong (READ)

- `_windowStates = new Map()` in `enable()` holds `{instructions, mapped, dispatched, notifyIds}`
  per `Meta.Window`. `_getState(window)` adds an entry on first use and is called for every new
  window (`_claimInstructions` from `_handleWindowCreated`) and every map (`_handleActorMap`).
  Read on `main` `0305097`, `assets/gnome/modern/extension.js` and `assets/gnome/legacy/extension.js`.
- Nothing called `_windowStates.delete`. `disable()` cleared `_heldWindows` and `_armedSpawns` but
  not `_windowStates`. So every closed window's JS wrapper, and the `Meta.Window` behind it, stayed
  reachable until gnome-shell exited.
- The only `unmanaged` handler was in `_handleWindowCreated`, for windows no arm claimed, and it
  only disconnected the discovery handlers. It did not remove the entry.
- The other per-window stores already clean up: `_anchors`, the cloak watchdogs and snapshots, the
  X11 watches, `_skippedEffectsActors`, and `_vtePidCache` (capped at 128).

## Why names and targeting are unchanged (READ)

- `_findWindow(target)` searches the live window list by id, pid, `wm_class` and
  `gtk_application_id`. It never reads `_windowStates`.
- Arm names live in `_armedSpawns`, a separate map that already drops an entry when a window
  claims it.
- The CLI selectors (`--id`, `--class`, `--title`, `--pid`, `--focused`, `src/cli/args.rs`) all
  resolve against live windows.
- The record's `dispatched` flag must last while the window is open, because it stops a second
  placement on a later map. The fix keeps the record for the whole life of the window and removes
  it only on `unmanaged`.

## The change

1. `_getState` connects `unmanaged` once, when it creates a record, to a new `_forgetWindow`.
2. `_forgetWindow` disconnects the record's handlers, deletes the record, drops any hold in
   `_heldWindows`, and remembers the window in a `WeakSet` of closed windows.
3. `_getState` on a closed window returns a record it does not store, so a late call cannot leave
   an entry that no `unmanaged` will ever remove. A `WeakSet` does not keep the window alive.
4. `disable()` disconnects every record's handlers and clears the map.
5. Side effect (READ): before, a `notify::wm-class` retry handler could still run after `disable()`
   and claim on a disabled extension. It is now disconnected in `disable()`.
6. Test stand-ins without `connect()` keep their record until `disable()`, as before.

Same 36 lines in both copies (`git diff --stat 0305097 HEAD` in `data/branch-diffstat.txt`).

## Tests (MEASURED)

| Check | Branch `fix/window-state-leak` | `main` `0305097` |
| :-- | :-: | :-: |
| `node --test tests/*.js` | 275 pass, 0 fail | 261 pass, 0 fail |
| new `tests/window_state_leak_test.js` | 14 pass, 0 fail (7 modern, 7 legacy) | not present |
| `cargo test --locked -p spawn-at -p spawn-at-core -p xtask` | 734 pass, 0 fail | not re-run |
| `cargo fmt --check` | clean | not re-run |
| `cargo clippy --locked --all-targets -- -D warnings` | clean | not re-run |

The 14 new tests, per copy: the record goes on close and no handler is left on the window; the
record stays while the window is open and a repeat lookup does not connect again; a lookup after
close stores nothing; close releases a hold; `disable()` disconnects and empties the map; an
armed name still claims its window and a new arm claims the next one; 500 open-and-close cycles
leave the map empty.

## Live session (MEASURED, before the fix only)

- The deployed extension is not `main`: its `extension.js` sha256 is `8b176b…`, the texture-gate
  tree of PR #95 (`fix/x11-texture-gate`), not this branch (`data/sha256.txt`). So deploying this
  fix needs the same change on that branch or a build that has both.
- `data/shell-growth-before-fix.tsv`: gnome-shell pid 6197, 12 to 37 minutes after log-in, RSS 427
  to 439 MB, 3 to 6 windows open. One sample (01:41) had 5 s of main-thread stall in 30 s.
  GUESS: that sample overlapped a cargo build on the same machine; not checked.

## Not sure

- How much memory one leaked window holds. Not measured.
- Whether the 1 s stalls every 11 s came from this leak (a larger heap for the garbage collector
  to walk is a GUESS), from the Top Bar Organizer error loop (about 10.8 thousand errors on 12 Dec,
  outside spawn-at), or from both.
- The fix was tested with JS stand-ins under node, not in GJS. GJS can create a new wrapper for a
  window that is still open; the fix uses a `Map` keyed by the wrapper, as before, so it does not
  rely on the wrapper staying the same after close. The `WeakSet` check is skipped harmlessly if a
  new wrapper appears for a closed window (GUESS: such a call would then store one record that no
  `unmanaged` removes, the old behaviour for that one window).

## Not run

- Loading the fixed extension in a live or private GNOME Shell. Repository rules forbid touching
  the live extension without the owner's word, and the private-Shell harness was not used.
- A before-and-after memory measurement. The logger keeps running for 2 to 3 days.
- The legacy copy on a GNOME 42 to 44 Shell.

## How to undo

- Not merged and not deployed, so nothing on the machine changed. Delete the branch to drop it.
- After a merge: `git revert` the two commits (`301e1ab` fix, `d000600` tests).

## Installed (MEASURED)

2026-12-17 01:51 IST, at the owner's word ("Install it"). Backup:
`~/.local/share/spawn-at-backups/2026-12-17-window-state-leak/extension.js.before` (sha256 `8b176b…`).
New `extension.js` from `fix/window-state-leak-on-gate` = `fix/x11-texture-gate` `d5b9464` plus the
two commits cherry-picked (`f2608af`, `bee8d04`), sha256 `413a9ee…`; 290 of 290 node tests on that
branch. Against the installed file: 36 lines added, 0 removed; all other extension files identical.
After the copy `gnome-extensions info` showed Enabled yes, State ACTIVE, and the journal had no
spawn-at line. The code loads at the next log-out. Undo: copy the backup back, then log out.

## Corrections

Added 2026-12-20, from [`window-state-leak-02`](../window-state-leak-02/findings.md).

- **Limits of this run.** It measured no before-and-after memory figure. It does not show that the leak
  caused the 2.1 GB or the freezes. The Top Bar Organizer error loop is another candidate: 10,978
  errors in the session that reached 2.1 GB, 0 in the 3 sessions after it.
- "How to undo" says nothing on the machine changed. That was wrong from 01:51 IST on 2026-12-17, when
  the file was installed. The section "Installed" is right.
- "Not run" says the logger keeps running for 2 to 3 days. It stopped at the restart on 2026-12-17 at
  11:12 IST and has no samples of the fixed code.
- Added later on 2026-12-20: the restart was at 11:15 IST; 11:12 was the last sample. The logger has not
  been started again. Why: [`post-merge-cleanup-01`](../post-merge-cleanup-01/findings.md).
- The fixed code has been loaded since: GNOME Shell started on 2026-12-18 at 15:27 IST.
- The record moved from section 6.38 to 6.42, because 6.38 to 6.41 were taken by draft pages.
