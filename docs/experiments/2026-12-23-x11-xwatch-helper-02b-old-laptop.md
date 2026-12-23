# X11 content helper on the old laptop: rig port and GNOME 50 baseline (CC-X11-XWATCH-HELPER-02b)

**Status:** running. Record started 2026-12-23 17:10 IST.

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
- 17:13 the owner answered decision 3 (addendum 1): X11 tests continue on OLD-LAPTOP until he says
  otherwise.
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

### To do

- GNOME 50 baseline (running), then the cap tiers, slow windows and one-core check.
- TEST_LOG 6.53, evidence folder, site page, docs-site build, push, draft pull request.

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
| `run.rs` gets `kitty-clear`, `ffplay-black`, `xterm-black` | the round 2 versions were not copied; rebuilt from their descriptions |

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

No product code (`src/`, `crates/`, `assets/`) was changed.

## Skipped setups

VS Code (not installed, third-party repository), Qt 5 Assistant and Qt 6 Assistant (not installed).
