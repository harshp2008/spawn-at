# FLASH-DIAGNOSTICS-01: an opt-in flash watch for real-world use

Read `findings.md` first. It has the running Done / To do / Bugs lists, every choice with its undo,
and what was not run.

| Item | Value |
| :-- | :-- |
| When | 2026-12-25, from 21:49 IST (end time in `findings.md`) |
| Model | Claude Opus 5.5, unattended queue run `spawn-at-flash-diagnostics`, attempt 1 |
| Branch | `feat/flash-diagnostics`, from `origin/main` `b6dd398` |
| Machine | `harsh-patel-asus-vivobook` (the old laptop): Intel Core i7-10510U, 4 cores, 8 threads, 7.1 GiB RAM (7,405,760 kB), 7.5 GiB swap |
| Graphics | Intel UHD Graphics (CometLake-U GT2, driver `i915`) and NVIDIA GeForce MX250 (driver `nvidia`) |
| System | Ubuntu 26.04.1 LTS, GNOME Shell 50.1, kernel 7.0.0-56-generic |
| Tools | rustc 1.99.1, cargo 1.99.1, node v22.22.1, npm 9.2.0, gjs 1.88.0, git 2.53.0, gh 2.108.0 |
| Load at start | 0.60 (1 min), 13 `claude` processes, 5.5 GiB of swap in use |

Nothing was installed over this machine's spawn-at binary or extension. The live GNOME session
was not used. Every GNOME test ran in a private headless GNOME Shell in a `/tmp/w11c-sandbox.*`
folder, with our own test windows only.

| File | What it holds |
| :-- | :-- |
| `findings.md` | the story of the run: what was built, what was measured, choices, bugs, not run |
| `data/spike-capture.jsonl` | the first check that a Shell extension can read a window's own pixels (6 test windows, 2 sizes) |
| `data/rig-func2-*` | rig run with a 500 ms watch minimum: `records.jsonl` (one record per spawn, as `flash-watch list --json` prints it), `runs.tsv` (label, exit code, spawn time, `spawn --json` line), `list.txt` (`flash-watch list`) |
| `data/rig-func3-*` | the same with the 1000 ms minimum, plus `summary.txt` (`flash-watch summary`) |
| `data/rig-func4-*` | the same with the Shell asked for the shrunk picture (final code) |
| `data/cost1-*`, `data/cost2-*` | cost runs, before and after the shrink change. `shell.tsv`: watch state, spawn number, private Shell CPU ticks (100 per second) over the spawn and the 2.5 s after it, Shell RSS in kB before and after; `runs.tsv`: spawn times |

The rig runs used 18 spawns with the watch on (6 kinds of test window, 3 rounds, in a fixed order:
clean, white 150 ms, white 600 ms, grey patch 600 ms, black, moving square), then 2 with it off.
The cost runs used 4 blocks of 6 spawns of the clean window: on, off, on, off. The rig scripts are
throwaway files in the gitignored `scratch/flashdiag/` of the worktree and are not committed.
