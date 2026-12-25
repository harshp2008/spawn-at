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
