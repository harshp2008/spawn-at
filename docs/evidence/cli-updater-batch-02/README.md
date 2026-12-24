# CLI-UPDATER-BATCH-02: finishing the checks of cli-updater-batch-01, and the rest of #92

Read `findings.md` first.

| Item | Value |
| :-- | :-- |
| When | 2026-12-24, 16:36 to about 17:20 IST |
| Model | Claude Sonnet 5.6, unattended queue run `spawn-at-cli-followup` |
| Branch | `fix/cli-updater-batch` (draft PR #109); this run started at `9f9a6d8`, base `main` `9aa9458` |
| Machine | `harsh`: Intel Core Ultra 7 155H, 16 cores, 22 threads, 22 GiB RAM |
| System | Ubuntu 24.04.5, GNOME Shell 46.0 (Wayland), kernel 7.0.0-56-generic |
| Tools | rustc 1.98.1, cargo 1.98.1, node v24.24.0, npm 11.21.3, git 2.43.0, gh 2.45.0 |
| Load at start | 0.96 (1 min), 19 `claude` processes |

Nothing was installed over this machine's spawn-at binary or extension, and the live GNOME session
was not used.

| File | What it holds |
| :-- | :-- |
| `findings.md` | what was checked, what failed and was fixed, choices and their undo, what was not run |
| `data/release-build-tests.txt` | test output in the tagged copy and with the CI commands |
| `data/rig92-runs.tsv`, `rig92-messages.txt`, `rig92-later-windows.txt` | every rig run: case, exit status, time, JSON; the warnings; where late windows landed |
| `data/rig92-first-attempt.txt` | the first rig try, where the test client was wrong |
| `data/rig92-rig.sh.txt`, `rig92-inner.sh.txt`, `rig92-client.js.txt` | the rig. To rerun: put them in `scratch/rig92/` without `.txt` and call `rig.sh <before> <after> <outdir>` |
