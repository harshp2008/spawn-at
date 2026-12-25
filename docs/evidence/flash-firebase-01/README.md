# FLASH-FIREBASE-01: send flash watch records to Firebase, if the user says yes

Read `findings.md` first. It has the running Done / To do / Bugs lists, every choice with its undo,
what was not run, and what the owner must decide. The owner's steps to create the Firebase project are in
`firebase/README.md`.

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
local Firestore emulator, on 127.0.0.1, with a `demo-` project id (READ, Firebase emulator docs, not
checked again in this run: a `demo-` project has no real resources, so the emulator does not reach
Google for it). Nothing was installed over this machine's spawn-at binary or extension, and
the live GNOME session was not used.

| File | What it holds |
| :-- | :-- |
| `findings.md` | the story of the run: what was built, what was tested, choices, bugs, not run, owner steps |
| `data/rules-test-0-during-reload.txt` | a rules run against a stale hot-reloaded emulator (B2); does not test the committed rules |
| `data/rules-test-1.txt` | rules tests after the B1 fix: 12 of 12 |
| `data/rules-test-2.txt` | rules tests with a check per field plus the new diagnostics: 7 of 13 fail (B3) |
| `data/rules-test-3.txt` | rules tests with the envelope: 12 of 12 |
| `data/rules-test-final.txt` | rules tests at `65ef006`: 12 of 12 |
| `data/e2e-1.txt`, `data/e2e-2.txt`, `data/e2e-final.txt` | the 14-step end-to-end run (CLI against the emulator) with the CLI of `96162d3`, of `53e6e23` before it was committed, and of `65ef006` |
| `data/queue-cost.txt` | the spawn-path timing: 20 runs with sending on, 20 off, in microseconds |
| `data/tests-final.txt` | fmt, clippy, every test binary and the node tests at `65ef006` |

The end-to-end and timing scripts were throwaway (`scratch/`, not committed); each output file
prints its steps.
