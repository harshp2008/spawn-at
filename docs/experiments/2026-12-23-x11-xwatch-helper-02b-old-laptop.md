# X11 content helper on the old laptop: rig port and GNOME 50 baseline (CC-X11-XWATCH-HELPER-02b)

**Status:** stopped. A crash of the private test Shell at 23:04:33 ended the last step (the stop
rule). Started 2026-12-23 17:10 IST, rig idle from 23:05 IST. The run ended with no push and no pull
request. Both followed on 24 Dec, on the owner's standing yes (see Done).

**Next:** the private Shell crash gets its own investigation in a later run, before anyone raises the
wait above 250 ms.

**Machine: OLD-LAPTOP.** Results here are not comparable with the 21 Dec results, which ran on the
main laptop (GNOME 46.0).

## Metadata

| Item | Value |
| :-- | :-- |
| Model | ASUS VivoBook X521FL (`X521FL_S533FL`) |
| Processor | Intel Core i7-10510U, 4 cores, 8 threads |
| Graphics | Intel UHD (CometLake-U GT2), the private Shell's primary GPU; NVIDIA MX250, driver 580.196.07 |
| Memory | 7.1 GiB, 4 GiB swap file, 3.5 GiB zram (2.8 GiB of zram in use at the start) |
| OS | Ubuntu 26.04.1 LTS, kernel 7.0.0-56-generic |
| GNOME Shell, mutter | 50.1-0ubuntu1.5, 50.1-0ubuntu2.6 |
| XWayland | 24.1.10-1ubuntu0.1 |
| Display | eDP-1 1920x1080 at 59.98 Hz, scale 1.0; the private Shell has its own 1920x1080 virtual screen |
| Power | mains, power profile `performance`, no suspend on mains |
| Also running | the owner's desktop session, with Chrome and the Claude desktop app |
| Model that ran it | Claude Sonnet 5.6 |
| Branch | `docs/x11-xwatch-helper-02`, started on `1082f9d` |
| Rust | cargo 1.99.1, rustc 1.99.1; gcc 15.2.0 |
| spawn-at binary | the 21 Dec file, `DEV BUILD` 0.2.4, previous commit `45ad853`, sha256 `55f4be40…` |
| Extension under test | main: `extension.js` sha256 `413a9ee…` (same as `main` `9aa9458`); helper: `84174a6…` |
| Apps | Text Editor 50.1, Calculator 50.0, eog 49.1, Chrome 159.0.8154.112, ffmpeg 8.0.1, kitty 0.49.2, xterm 407 |

## Running record

### Done

- 17:12 committed the round 2 progress log and two dead ends (`8c634a0`).
- 17:10 to 17:17 Task A: rig ported, private GNOME 50 Shell started, guards tested.
- 17:13 the owner answered decision 3 (addendum 1): X11 tests continue on OLD-LAPTOP until the owner
  says otherwise.
- 17:15 the owner installed ffplay, xterm, eog, Xvfb, Node 22, npm and python3-numpy (apt log). No
  package was installed by this session.
- 17:18 Task B smoke started.
- 17:23 round 2 record, TEST_LOG 6.52 and the machine rule committed (`66cf732`, `296f7e4`).
- 17:33 smoke finished; rig port and smoke committed (`9a2d5c5`). 17:35 GNOME 50 baseline started.
- 18:10 the owner answered decision 1 (addendum 2): no 4000 or 10,000 ms cap tier on the black or
  clear apps (`ffplay-black`, `kitty-clear`, `xterm-black`). The other tiers, the slow-start windows
  and the one-core check run here after the baseline. The crash stop rule stays.
- 18:10 the owner answered decision 2 (addendum 2): after the write-up and the docs build, push
  `docs/x11-xwatch-helper-02` (no force) and open one draft pull request based on
  `docs/x11-xwatch-helper` (#107). Docs and test data only. Never merged or marked ready.

- 18:20 addendum 3: when everything is finished or stopped, check the private Shell and all started
  processes are gone and the live Shell is fine, then write `scratch/prompts/02b.done` in the
  `spawn-at` repository (end time, last commit, pull request link, "rig idle"). A follow-up run
  starts when that file appears.
- 19:40 GNOME 50 baseline finished: 80 of 80 cells exited 0, 16 of 16 isolation checks OK.
- 19:48 found that other jobs on this laptop (a `pytest` suite of another project, a CPU burner of
  another session) had loaded it up to 25 from about 19:00. They were left alone. Runs with a
  1-minute load over 4 are reported apart (95 of 800), and the extra calculator rounds are redone.
  Every later batch waits for a load under 2.5 before it starts a private Shell.

No decision from the prompt is still open.

- 19:49 to 20:14 waited for the laptop to go quiet. 20:14 to 21:01 calculator rounds repeated.
- 21:01 to 21:45 caps 1000 and 1500 ms; 21:45 to 22:06 caps 4000 and 10,000 ms on the 6 ordinary
  setups; 22:06 to 22:21 slow windows at 250 ms; 22:21 to 22:48 one-core check.
- 22:48 slow windows at 4000 and 10,000 ms. 23:04:33 the private Shell crashed in the last cell.
  Stopped; nothing rerun or investigated. Live Shell unchanged, no rig process or sandbox left.
- 23:05 onwards: analysis of the data already collected, write-up, docs checks, local commits.

- 24 Dec, after the run: the owner's standing yes of 23 Dec is to publish to GitHub without asking,
  and not to merge. The branch is pushed (no force) with one draft pull request, #108, on
  `docs/x11-xwatch-helper`. Only documentation was edited for this; no build or test run was started,
  because another run was measuring on this laptop.

### To do

- Nothing in this run.
- A later run: investigate the private Shell crash of 23:04:33 (the same chain as on GNOME 46). It
  comes before anyone raises the wait above 250 ms. It is not known whether the released extension
  can hit it.

### Counts

| Batch | Runs | Cells | State |
| :-- | --: | --: | :-- |
| Smoke | 90 | 18 | done |
| Baseline, rounds 211 to 218 | 800 | 80 | done, partly loaded |
| Calculator repeat, rounds 231 to 235 | 100 | 10 | done |
| 1000 and 1500 ms | 260 | 26 | done |
| 4000 and 10,000 ms, ordinary setups | 120 | 12 | done |
| Slow windows, 250 ms | 80 | 8 | done |
| One core | 180 | 18 | done |
| Slow windows, 4000 and 10,000 ms | 71 of 80 attempted | 7 of 8 | crashed in the 8th cell |

The last row is 70 runs in the data file and one run of the crashed cell that finished before the
crash. Every finished run was XWayland.

### Sandboxes

Each private Shell had its own `/tmp/xflash-priv.XXXXXX`, 4.3 to 14 MB, removed when it stopped.
None is left. `scratch/root/` in the worktree stays (gitignored, 4.6 GB, mostly build output and run
folders); delete it with `rm -rf --one-file-system scratch/root` when the data is no longer wanted.

## Task A: the rig on GNOME 50

The private headless Shell came up on the first try with `Running GNOME Shell (using mutter 50.1)`,
XWayland on `:2` (managed services on `:3`), both extensions `ACTIVE` and the isolation check OK.

Every X tool refused the live displays `:0` and `:1`, and the private Shell's second display `:3`, and
accepted `:2`. With a fake sandbox file that claimed `:0` or `:1` was private, the guard still refused
because the live Shell holds those sockets (MEASURED, `docs/evidence/x11-blank-frame-05/data/guard-tests.txt`).

### Changes made to the rig

All are in the gitignored `scratch/root/`. The exact lines are in
`docs/evidence/x11-blank-frame-05/data/rig-gnome50.diff`. To undo, copy the files back from
`scratch/root/orig-mainlaptop/`.

| Change | Why |
| :-- | :-- |
| `rig/` rebuilt from `origin/exp/x11-flash-05-ds` (`f7f5e06`) | the copied `rig` and `bin` links pointed into a worktree that is not on this laptop |
| C tools rebuilt with `-DLIVE_SHELL=4500`; the build now fails without it | the live Shell pid was written into the source as 6613 |
| `guard.h` added to `xwatch` and `slowwin` | they had no display guard at all |
| `iso.sh` reads the live pid and start time from `live-host.sh` | the main laptop's values were written into it |
| `rig.sh` passes the live `DISPLAY` and `WAYLAND_DISPLAY` to `psh-start.sh` | this session's shell has neither, so the live values would have been recorded as blank |
| `psh-start.sh` also unsets `DISPLAY` | the private Shell must not inherit the live one |
| `psh-start.sh` drops `--sm-disable` | GNOME 50 has no such option |
| Probe extension metadata allows GNOME 50 | it allowed 46 only |
| `psh-stop.sh` uses `rm -rf --one-file-system` and records the sandbox size | the owner's sandbox rule |
| `arms.sh` stops if the private Shell does not start | it went on regardless |
| `suite.sh` takes `MAXRUNS` | to run exactly 5 per setup in the smoke |
| `run.rs` gets `kitty-clear`, `ffplay-black`, `xterm-black`, later `slowwin-2`, `-4`, `-8`, `-never` | the round 2 versions were not copied; rebuilt from their descriptions |
| `arms-tiers.sh` (a copy of `arms.sh`): safe one-core pin, wait for a quiet laptop | later batches |
| New `baseline.sh`, `remaining.sh` and a table script | the batch order of addenda 1 and 2, and the tables |

The three rebuilt apps may differ from round 2's: `kitty` with `background_opacity=0`, `ffplay` showing
a lavfi black source through SDL's X11 driver, and `xterm -bg black -fg white`. The two terminals run
`printf 'test$ '; sleep 600` instead of a user shell, so the real home is not read or written.

## Bugs found in the rig

| Bug | Where it started | State |
| :-- | :-- | :-- |
| Rig copy incomplete (dangling `rig`, `bin` links; round 2 tool changes lost) | the copy from the main laptop | rig rebuilt; round 2 tool changes still only on the main laptop |
| Live Shell pid fixed in the C guard | round 1 `xready.c` | fixed (build flag) |
| `xwatch`, `slowwin` had no display guard | `x11-blank-frame-02` and round 2 | fixed |
| A shell without `DISPLAY` would record a blank live display | `psh-start.sh` of `x11-flash-02` | worked around in `rig.sh` |
| A failed Shell start did not stop `arms.sh` | round 2 | fixed |
| The one-core check refused only the main laptop's live Shell pids | round 2 | fixed in `arms-tiers.sh` |
| No slow-window apps in the rebuilt driver | the copy from the main laptop | added |
| Nothing waited for a quiet machine | rounds 1 and 2 | added (`QUIET_MAX`) |
| The summary script threw away every GNOME 50 run, which the log labels `X11` | `arms2.py`, round 2 | accepts both labels |
| The one-core check does not move an already running XWayland to the one CPU | round 2 | not fixed |

No product code (`src/`, `crates/`, `assets/`) was changed.

## Skipped setups

VS Code (not installed, third-party repository), Qt 5 Assistant and Qt 6 Assistant (not installed).

## Results

The numbers, the crash, what was not run and what is not sure are in
`docs/evidence/x11-blank-frame-05/findings.md`. The site page is 6.53.

## Checks after the write-up

Run on OLD-LAPTOP with `DISPLAY`, `WAYLAND_DISPLAY` and the session bus address unset. All exited 0.

- `cargo xtask docs-site`: no broken internal link, no missing id, no third-party request.
- `cargo fmt --check` and `cargo clippy` as in CI.
- `cargo test -p spawn-at -p spawn-at-core -p xtask`: 743 passed. spawn-at 489, 10, 7, 1, 19, 3, 1;
  core 61, 2, 2; xtask 146, 2.
- `cargo test -p spawn-at-verify --features tui,fixture`: 639 passed, 5 ignored. Per binary: 355, 22,
  12, 1, 5, 7, 4 (4 ignored), 20, 5, 1, 1, 13, 5, 4, 6, 21, 6, 6, 145 (1 ignored).
- `node --test tests/*.js`: 297 passed.

No product file differs from `1082f9d`.

## Undo

Nothing in the product changed, so there is nothing to revert there. The commits on
`docs/x11-xwatch-helper-02` after `1082f9d` are documentation and test data; drop the branch or
`git revert` them. The rig: copy the files back from `scratch/root/orig-mainlaptop/`.
