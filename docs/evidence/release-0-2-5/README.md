# release-0-2-5: preparing spawn-at 0.2.5 with the GNOME crash fix

Read `findings.md` first. The full run record is `docs/experiments/2026-12-26-release-0-2-5.md`.

| Item | Value |
| :-- | :-- |
| When | 2026-12-26, from 04:23 IST |
| Model | Claude Sonnet 5.6, unattended queue run `spawn-at-release-crashfix` |
| Branch | `spawn-at-release-crashfix` (draft PR #117), base `main` `b6dd398`, contains #114 (`06cd037`) |
| Machine | `harsh`: Intel Core Ultra 7 155H, 16 cores, 22 threads, 22 GiB RAM |
| System | Ubuntu 24.04.5, GNOME Shell 46.0 (Wayland), kernel 7.0.0-56-generic |
| Tools | rustc 1.98.1, cargo 1.98.1, node v24.24.0, npm 11.21.3, git 2.43.0, gh 2.45.0 |

Nothing was installed over this machine's spawn-at binary or extension. No GNOME Shell was started.

| File | What it holds |
| :-- | :-- |
| `findings.md` | what was checked, what was found, what was not done |
| `data/tests-main-crates.txt` | test result lines of `spawn-at`, `spawn-at-core`, `xtask` |
| `data/tests-verify.txt` | test result lines of `spawn-at-verify` |
| `data/tests-node.txt` | node test totals with the fix |
| `data/tests-node-old-extension.txt` | the same tests against the extension of `main` `b6dd398` |
| `data/rehearsal.txt` | the tag build in a throwaway repository and `install.sh` against the built files (end of the output) |
