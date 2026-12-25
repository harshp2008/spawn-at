# FLASH-FIREBASE-01: send flash watch records to Firebase, if the user says yes

Read `findings.md` first. It has the running Done / To do / Bugs lists, every choice with its undo,
what was not run, and the steps the owner must take to create the Firebase project.

| Item | Value |
| :-- | :-- |
| When | 2026-12-26, from 01:44 IST (end time in `findings.md`) |
| Model | Claude Opus 5.5, unattended queue run `spawn-at-flash-firebase`, attempt 1 |
| Branch | `feat/flash-firebase`, from `origin/feat/flash-diagnostics` `86dbaac` (draft PR #113, not merged) |
| Machine | `harsh-patel-asus-vivobook` (the old laptop): Intel Core i7-10510U, 4 cores, 8 threads, 7.1 GiB RAM (7,405,760 kB), 7.5 GiB swap |
| Graphics | Intel UHD Graphics (CometLake-U GT2, driver `i915`) and NVIDIA GeForce MX250 (driver `nvidia` 580.196.07) |
| System | Ubuntu 26.04.1 LTS, GNOME Shell 50.1, kernel 7.0.0-56-generic |
| Tools | rustc 1.99.1, cargo 1.99.1, node v22.22.1, npm 9.2.0, gjs 1.88.0, curl 8.18.0, git 2.53.0, gh 2.108.0 (emulator versions in `findings.md`) |
| Load at start | 0.67 (1 min), 11 `claude` processes, 1.5 GiB of RAM free for use, 6.2 GiB of swap in use |

Nothing was sent to a real Firebase project or any other real endpoint. Every send went to the
local Firestore emulator, on 127.0.0.1, with a `demo-` project id (the emulator refuses to reach
Google for those). Nothing was installed over this machine's spawn-at binary or extension, and
the live GNOME session was not used.

| File | What it holds |
| :-- | :-- |
| `findings.md` | the story of the run: what was built, what was tested, choices, bugs, not run, owner steps |
| `data/` | raw output of the emulator runs and the test counts (listed in `findings.md`) |
