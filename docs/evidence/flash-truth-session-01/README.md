# FLASH-TRUTH-SESSION-01: the first filmed session of the flash truth rig

Read `findings.md` first.

| Item | Value |
| :-- | :-- |
| When | 2026-12-31, 01:26 to 04:20 IST (Correction 2026-12-31: this said `END_TIME`; the end time is from the run's report) |
| Model | Claude Opus 5.5, unattended queue run `flash-truth-session`, attempt 1 |
| Branch | `exp/flash-truth-session`, from `origin/feat/flash-truth-rig` `2522ad2` (which is based on `origin/main` `b6dd398`) |
| Machine | `harsh-patel-asus-vivobook`: ASUS VivoBook X521FL_S533FL, Intel Core i7-10510U (4 cores, 8 threads), 7.1 GiB RAM |
| System | Ubuntu 26.04.1 LTS, kernel 7.0.0-56-generic, GNOME Shell 50.1 (Wayland), one screen 1920x1080 at 59.977 Hz |
| Tools | rustc 1.99.1, cargo 1.99.1, ffmpeg 8.0.1, adb 1.0.41 (37.0.3), OpenJDK 17.0.21.1 (only for the app build that was stopped) |
| Phone | Samsung Galaxy A55, SM-A556E, Android 17 (build CP2A.260605.016.A556EXXSJEZK2), Samsung Camera 17.0.00.82, over Wi-Fi adb |
| spawn-at under test | the installed `spawn-at` "DEV BUILD 0.2.4" (`~/.local/bin/spawn-at`, commit `777867c-dirty`) and its installed GNOME extension; nothing was installed or changed |
| Load | see `data/load.txt`; the QUIET file was set for each filmed round |
What the run was: the phone, on a tripod, filmed the laptop screen in Samsung's Slow motion mode
while windows opened: our own test window, planted flashes (a block the overlay itself draws at the
top-left corner for one frame), and in round 2 blank Chrome, VS Code and GNOME Calculator windows
opened through spawn-at. The laptop turned each clip into a verdict (flash, clean, no window,
cannot judge).

Superseded in part by `docs/evidence/flash-truth-missed-plants-01/` (2026-12-31): its analysis
finds all 10 planted flashes (this run's analysis found 7), and the Chrome frames this run called
flashes are GNOME's open animation. This run's verdict files are left as they were.

The clips themselves are not in the repository: each is 30 to 120 MB. They stay on the old laptop
in the worktree's `scratch/long/` only until the worktree is removed; the report says what was kept.

| File | What it holds |
| :-- | :-- |
| `findings.md` | what was done, every number, bugs, choices and their undo, what was not run |
| `data/proof1/` | the 9-clip proof run (02:02 to 02:05): plan, `runs.jsonl`, verdicts with `--shift-px` 1 and 2 |
| `data/long/` | the 50-clip long session: plan, `runs.jsonl`, verdicts before the brightness fix, and the 20 static clips after it |
| `data/round2/` | the 35-clip round 2: plan, `runs.jsonl`, `verdicts.jsonl`, `summary.tsv`, the planted counters, the analysis output, and 2 proof pictures (Chrome, VS Code: flagged frame, its marks, final frame) |
| `data/phone/` | the camera log lines that show voice commands starting recordings; every phone setting change with its undo |
| `data/journal.txt` | the GNOME journal lines about window warnings and spawn-at since 30 Dec 21:00 |
| `data/load.txt` | `uptime` at the start and end of each filmed round |

Design and steps: `docs/DESIGN_FLASH_TRUTH_RIG.md`. Earlier run (built without the phone):
`docs/evidence/flash-truth-rig-01/`. Site page: not on the site yet (TEST_LOG entry 6.64).
