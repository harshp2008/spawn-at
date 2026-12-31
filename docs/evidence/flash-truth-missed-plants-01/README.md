# FLASH-TRUTH-MISSED-PLANTS-01: why 3 of 10 planted flashes were missed, the fix, and a re-film

Read `findings.md` first.

| Item | Value |
| :-- | :-- |
| When | 2026-12-31, 05:04 to about 11:30 IST (a usage-limit pause from about 08:00 to 09:50) |
| Model | Claude Opus 5.5, unattended queue run `flash-truth-missed-plants`, attempt 1 |
| Branch | `exp/flash-truth-missed-plants`, from `origin/exp/flash-truth-session` `dad297f` (draft PR #124) |
| Machine | `harsh-patel-asus-vivobook` (the old laptop): Intel Core i7-10510U, 4 cores, 8 threads, 7.1 GiB RAM |
| System | Ubuntu 26.04.1 LTS, kernel 7.0.0-56-generic, GNOME Shell 50.1 (Wayland), one screen 1920x1080 at 60 Hz |
| Tools | rustc 1.99.1, ffmpeg 8.0.1 |
| Phone | Samsung Galaxy A55 (SM-A556E), Samsung Camera in Slow motion (1280x720, about 200 pictures/s), Wi-Fi adb |
| spawn-at under test | the installed `spawn-at` "DEV BUILD 0.2.4" (`~/.local/bin/spawn-at`, commit `777867c-dirty`); nothing installed or changed |

What the run was: the saved clips of FLASH-TRUTH-SESSION-01 were read again picture by picture to
find why the planted flash was missed in 3 of 10 clips. The analysis was fixed, tested on
excerpts of those clips, and run again on all 85 saved clips. Then a short new round was filmed.

| File | What it holds |
| :-- | :-- |
| `findings.md` | what was done, every number, bugs, choices and their undo, what was not run |
| `data/proof/` | proof pictures: labelled phone pictures of the 3 missed clips, and the old "before" views that held the plant |
| `data/trace/` | per-picture reads of the 3 missed clips: what each strip read, and the plant's brightness |
| `data/reanalysis/` | verdicts of the saved clips: the old build, the first fix (`6a230af`) and the final build (`9dbfb3d`: `round2-verdicts-9dbfb3d.jsonl`, `long-session-verdicts-9dbfb3d.jsonl`); `opening-frames-9dbfb3d.tsv` lists every frame taken as the open animation in all 155 clips (clip, counter, model, scale or progress, fade); 2 VS Code pictures |
| `data/round3/` | round 3 (filmed 06:01 to 06:25): the plan, the load before and after, the 1-clip camera check, the final verdicts with proof pictures of every flagged clip, and `journal.txt` (the run's journal lines about spawn-at and Shell assertions) |
| `data/harsh-0603/` | the 4 runs around Harsh's 06:03 sighting: proof pictures, frame tables, and GNOME Shell 50.1's open animation code |

Binaries: `truth-rig` built from `6a230af` judged the first re-run, from `9dbfb3d` the final one.

The clips are not in the repository (30 to 120 MB each). The 4 small excerpts used by the test
are in `crates/spawn-at-verify/tests/fixtures/truth/`. The 70 round 3 clips (4.4 GB) and the
overlay's frame log are kept on the old laptop in
`~/spawn-at-archive/flash-truth-missed-plants-01/round3/`; delete with
`rm -rf ~/spawn-at-archive/flash-truth-missed-plants-01` once they are no longer wanted. The
round 2 and long-session clips stay where FLASH-TRUTH-SESSION-01 left them (its worktree's
`scratch/long/`).
