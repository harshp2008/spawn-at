# FLASH-DIAGNOSTICS-01 findings

**Status:** done for this run (draft pull request, not merged). **Run date:** 2026-12-25, 21:49 to
about 23:59 IST, in two sessions (a usage limit stopped the first at about 23:35). Website page:
experiment 6.56 (`docs-site/src/content/docs/experiments/6-56-opt-in-flash-watch.md`), live only
when the owner merges the pull request.

## The question

Harsh asked (25 Dec, 18:21 IST) for a diagnostic that runs in the background while people use
spawn-at on their own computers. It is opt-in. It records when a window flashes and when it does
not, with the computer's facts (CPU, RAM, swap, load) at that moment, so we learn whether
"no flash" holds in real use and not only in our test rig. Nothing is sent anywhere yet.

## Prerequisite

This run is meant to build on `spawn-at-03-finish` (the stricter per-pixel test). Its two pull
requests, #111 (`exp/x11-marker-03`, docs) and #112 (`feat/x11-marker-gate`), are **still unmerged
drafts**. Its per-pixel test is a throwaway script (`strict.py`, in that run's gitignored
`scratch/`), not code in the repository. So this run starts from `origin/main` and writes its own
version of the same method into the extension. It does not need either PR. NEEDS_HARSH: see the
end of this file.

## Running lists

### Done

- Spike: a Shell extension can read a window's own pixels after it is shown, inside a private
  headless GNOME Shell 50.1, with `Meta.WindowActor.paint_to_content(null)` and
  `Shell.Screenshot.composite_to_stream`. MEASURED, `data/spike-capture.jsonl`: 6 test windows
  (clean, late white, black; 640x480 and 1600x1000), 0 errors, no Shell crash. The late-white
  window's first capture had a mean red of 252 and the later one 73, so the white first frame is
  visible to this method.

- `flash_compare.js` (per-pixel test, pure, 42 node tests with the five planted flashes of the
  25 Dec proof at 640x480, 1100x760 and 1920x1080, all found; identical and +20 noise pictures
  clean). Commits `5b353a1`, `0309f27`.
- `flash_watch.js` (watch lifecycle, 14 node tests with a fake host). Commit `1badc8f`.
- Extension wiring, protocol 8, `flash_capture.js` (Shell calls), 7 node wiring tests.
  Commit `3b782f8`.
- `spawn-at-core::flash_watch` (records, /proc parsing, cause guess, summary; 16 Rust tests) and
  the shared result fixtures with a node contract test. Commit `643e1c1`.

- CLI: `src/flash_watch.rs` (folder, consent, pending, collect, machine facts; 14 tests),
  `src/commands/flash_watch.rs` (on/off/status/list/summary/delete and the install question;
  7 tests), the spawn hook. Commit `aa0d58d`. `cargo test -p spawn-at`: 531 unit tests passed,
  plus 7 integration binaries (10, 7, 1, 19, 3, 8, 1), 0 failed (MEASURED, 25 Dec ~23:30 IST).
  Node, at `3b782f8`: 356 of 356 passed.

- Second session (from 23:20 IST): workspace clippy clean; all CI test commands passed (counts
  below). Rig run with the real CLI and extension in a private Shell (results below); the watch
  minimum raised to 1000 ms (`a8beadb`); the Shell asked for the shrunk picture (`e439e68`); the
  notice names the cost (`4b799bf`); spawn and mechanics tests for the key (`2c1fcdd`); docs.

### To do (later runs, not this one)

- Run the watch on a real GNOME desktop with real apps (needs the owner: it means installing the
  extension and logging out).
- XWayland windows and the cause guesses for them are untested in the rig.
- Decide how records are sent, if at all (`docs/DESIGN_FLASH_WATCH_SENDING.md`).
- Log the shrunk picture size once, to settle whether the Shell honours scale 1/s.

## Results of the second session

### The watch in a private Shell (MEASURED, `data/rig-func2-*`, `rig-func3-*`, `rig-func4-*`)

Private headless GNOME Shell 50.1, the real `target/debug/spawn-at` and the worktree's extension,
our own GTK4 test windows at 900x640, 3 rounds of 6 kinds, then 2 spawns with the watch off. Load
7 to 11 during the runs (other runs on the laptop; `uptime` before each run is in the TEST_LOG
entry).

| Window | 500 ms minimum | 1000 ms minimum | 1000 ms, Shell shrinks (final) |
| :-- | :-- | :-- | :-- |
| Draws its picture at once | 3 of 3 clean | 3 of 3 clean | 3 of 3 clean |
| White for 150 ms, then the picture | 3 of 3 flash | 2 of 3 flash, 1 clean | 3 of 3 flash |
| White for 600 ms, then the picture | 2 of 3 flash, 1 clean | 3 of 3 flash | 3 of 3 flash |
| A 30x30 grey patch for 600 ms | 2 of 3 flash, 1 clean | 3 of 3 flash | 3 of 3 flash |
| All black | 3 of 3 cannot judge | 3 of 3 cannot judge | 3 of 3 cannot judge |
| A square that moves every 16 ms | 3 of 3 cannot judge | 3 of 3 cannot judge | 3 of 3 cannot judge |
| Watch off | 0 records of 2 spawns | 0 of 2 | 0 of 2 |

- The first rig run gave no records at all: the test windows were not matched, because their app
  id (`org.example.FdLate`) is not the command name. The extension logged `REJECT_UNMATCHED`. The
  rig now passes `-c <app id>`. Not a bug of the watch; spawn-at needs the class for such apps.
- The 150 ms white window that was clean once redrew once after the reveal with the same picture
  (3 captures, 1 redraw). So its white frame was still behind the cloak, which is spawn-at doing
  its job (GUESS from the record; pixels are not stored).
- The patch was found as 0.2 % of the window, size class "tiny"; 30x30 in 900x640 is 0.16 %.
- Privacy check on all 18 final records: 0 matches for `title`, `/tmp`, `harsh`, `w11c`,
  `org.example`. Folder mode 0700, files 0600.

### Cost (MEASURED, `data/cost1-*`, `data/cost2-*`)

QUIET file set for the measurement. Load at the start: 11.04 (1 min), 12 `claude` processes, swap
7.4 of 7.5 GiB used; at the end 8.94. Alternating blocks of 6 spawns of the clean window: on, off,
on, off (12 each).

| | Watch on | Watch off |
| :-- | --: | --: |
| Shell CPU per spawn, median, before the shrink change | 215 ms | 120 ms |
| Shell CPU per spawn, median, after | 180 ms | 115 ms |
| `spawn` time, median, after (first cold spawn left out) | 658 ms | 623.5 ms |
| Shell RSS change over the 24 spawns | -1 MB (cost1), +19 MB (cost2) | |

Main-thread time of the watch per window (capture plus compare, from the records): 7 to 68 ms,
18 windows (`rig-func4`). The rest of the Shell CPU (the shrink and the PNG it makes) runs off the
main thread (READ: `composite_to_stream` is async; GUESS that it runs in a worker thread).

### Tests (MEASURED, at `2c1fcdd` plus docs)

| Target | Run | Ignored |
| :-- | --: | --: |
| `spawn-at` | 582 | 0 |
| `spawn-at-core` | 80 | 0 |
| `xtask` | 149 | 0 |
| `spawn-at-verify` `tui,fixture` | 639 | 5 |
| Node `tests/*.js` | 358 printed (351 local + 6 install-script + 1 loader) | 0 |

Baseline at `main` `b6dd398` (from the Testing page, counted 2026-12-24): 559, 64, 149, 639,
Node 293. No count went down. `cargo fmt --check` and workspace clippy with `-D warnings` clean.

### Bugs

- B1 (found and fixed in this run, never shipped): the 46 px top band covered the whole of a
  window lower than 47 px, so every picture of it compared as clean. Found by a node test whose
  fake picture was 40x30. Fixed in `0309f27`: at most a quarter of the height is skipped.
- B2 (found and fixed in this run, never shipped): with a 500 ms watch minimum, 2 of 6 windows
  that changed about 500 ms after the reveal were recorded as clean. Fixed in `a8beadb` (1000 ms);
  then 6 of 6 caught, twice (`rig-func3`, `rig-func4`).
- B3 (already on `main`, not fixed): `tests/late_resize_test.js` ("a second resize during the
  extra frame wait is also corrected ...") fails now and then under load: 1 of 6 runs of that file
  on `main` `b6dd398`, 0 of 6 on this branch, and once in 6 full Node runs on this branch. A
  second full run had one failure whose name was not kept. Both full runs passed when repeated.

### Choices (each with its undo)

- C1. The per-pixel test runs inside the extension (JavaScript), on pictures shrunk to at most
  480 px a side, not in the CLI. Why: the pictures then never leave the Shell's memory, so no
  screenshot is ever written to disk. Undo: drop `flash_compare.js` and send pictures out; not
  advised for privacy.
- C2. Thresholds copied from the 25 Dec `strict.py` (24 of 255 per channel, one 4x4 block, a
  46 px top band). Undo: change `RULE` in `flash_compare.js`; the node tests name each value.
- C3. A watch ends after 150 ms with no redraw (earliest 500 ms, latest 1500 ms after the
  reveal); at most 8 pictures, at most 4 windows at once. Undo: `WATCH` in `flash_watch.js`.
  Correction (2026-12-25, second session): the earliest end is now 1000 ms, see B2 and C7.
- C4. The opt-in is its own consent file, `$XDG_STATE_HOME/spawn-at/flash-watch/consent.json`,
  not a key of `config.toml`. Why: "off" and "delete everything" are then one file and one
  folder, and the consent names the version of the notice the user agreed to. Undo: add a
  `Key` in `settings.rs` and read it instead.
- C5. The extension's protocol goes from 7 to 8. An older extension drops the key and watches
  nothing; the CLI then records `no_result` after 2 minutes. Undo: revert `3b782f8`.
- C6. Window kinds the watch cannot judge are named, never counted as flash or clean:
  still redrawing at the end, dark or see-through with no change, closed during the watch,
  pictures that failed. Undo: none needed; it only adds a verdict.
- C7. The watch lasts at least 1000 ms (was 500). A window that does not redraw still costs only
  two pictures. Undo: revert `a8beadb`.
- C8. `composite_to_stream` is asked for the picture at scale 1/s; the code still shrinks it
  itself if it comes back larger. Shell CPU per watched spawn fell from about 95 to about 65 ms
  above an unwatched one. Undo: revert `e439e68`.
- C9. `install` asks only in a terminal, only on a backend whose extension reveals windows, and
  only when no choice is stored (or a yes was given to an older notice). A no is stored too, and
  `flash-watch off` stores a no, so updates and reinstalls never ask again. Undo: in
  `FlashWatchDir::should_ask`, return true when `enabled` is false.
- C10. `uninstall` leaves the flash watch folder, like the config file. The user deletes records
  with `flash-watch delete` or `off --delete`. Undo: remove the folder in the uninstall flow.
- C11. Only the command's file name is recorded (`app_name`), not the window's app id or class
  and never a title, path or argument. Undo: add a field to `SpawnContext`; would need a new
  notice version.
- C12. The branch starts from `main` and writes its own copy of the per-pixel method, because
  #111 and #112 are not merged. Undo: none needed. But #112 (`feat/x11-marker-gate`) also sets
  the extension's `ProtocolVersion` to 8, and both branches change the same 8 files
  (`extension.js`, `validator.js`, `spawn.rs`, `deploy.rs`, `mechanics.rs`, `needs_logout.rs`,
  `tests_entry.rs`, `dispatcher_test.js`; `git diff --name-only origin/main...<branch>`, checked
  2026-12-25). Whichever merges second must rebase and take protocol 9.

## Revert steps

All of this run is on `feat/flash-diagnostics`; nothing is on `main`. To drop it: close the draft
pull request and delete the branch. To drop only part: `git revert` the commits listed in Done
(each is one step). A user who turned the watch on can run `spawn-at flash-watch off --delete`, or
remove `~/.local/state/spawn-at/flash-watch/`.

## NEEDS_HARSH

1. Prerequisite: `spawn-at-03-finish`'s PRs #111 and #112 are still unmerged drafts. This branch
   does not depend on them (C12), but the item said to build on them.
2. Sending: nothing is sent. Pick an option in `docs/DESIGN_FLASH_WATCH_SENDING.md` (A, manual
   report file, is recommended), or none.
3. A live check: the watch was only run in a private Shell. A real desktop run needs the
   extension installed and a log-out, which this run must not do.
4. Protocol 8: merging this and releasing it means users must log out after the update before the
   watch works (CHANGELOG says so). #112 claims protocol 8 too (C12): choose the merge order; the
   second branch must be rebased onto the first and use 9.

## Not run

- A real GNOME session, real apps, XWayland windows (rules of the project and this run).
- The legacy extension (GNOME 42 to 44): it has no watch and still reports its old protocol.
- Other GNOME versions; a real graphics card inside the test Shell; an idle laptop.
- The install question by hand in a real terminal (it is covered by `should_ask` tests and the
  prompt length guard, not by an interactive run).
- A leak test longer than 24 spawns; the 1000-record cap with real use (it is unit-tested).

## Not sure

- Whether the Shell honours scale 1/s (C8): picture sizes were not logged.
- Whether the one clean 150 ms white window (rig-func3) was truly hidden by the cloak.
- How the cost compares on a real desktop; the load was 7 to 11 during every measurement.

## Corrections

- C3 above: the earliest end of a watch is 1000 ms, not 500 ms (2026-12-25, second session).

## Spike numbers (MEASURED, `data/spike-capture.jsonl`)

`paint_to_content` with a clip rectangle returned a 28x188 texture for a 640x480 frame, so the
clip is not in the units we expected. Without a clip it returns the whole buffer (668x509 with the
shadow), and `composite_to_stream` crops the frame out of it. The time from the call to the
finished picture (PNG made in memory, then thrown away) was about 11 to 14 ms for 640x480 and 48 to
62 ms for 1600x1000, plus 1.6 to 5 ms to shrink it. That is wall time, not CPU time on the Shell's
main thread; the CPU cost is measured later in this run.

## Tracker entry (old laptop)

- Item: `spawn-at-flash-diagnostics`, attempt 1, 2026-12-25 21:49 to about 23:59 IST, laptop
  `harsh-patel-asus-vivobook` (i7-10510U, 8 threads, 7.1 GiB RAM, 7.5 GiB swap, Ubuntu 26.04.1,
  GNOME Shell 50.1).
- Result: `spawn-at flash-watch` built, opt-in, local only; draft pull request #113 on
  `feat/flash-diagnostics` from `main` `b6dd398`. Private-Shell rig: 9 of 9 late test windows
  flagged, 3 of 3 steady ones clean, 6 of 6 dark or animated "could not be judged"; about 0.065 s
  of Shell CPU per watched spawn.
- Tests: `spawn-at` 582, `spawn-at-core` 80, `xtask` 149, `spawn-at-verify` 639 (+5 ignored),
  Node 358; fmt and clippy clean.
- Open: NEEDS_HARSH 1 to 4 above (#112 also claims protocol 8); B3 (an old flaky Node test).
- Next run: a live desktop check of the watch with real apps, after the owner installs the branch
  build and logs out; or the manual report file (option A) if the owner picks it.
