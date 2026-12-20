# POST-MERGE-CLEANUP-01: checks after the leak fix, the texture gate and the docs dates were merged

Read `findings.md` first.

| Item | Value |
| :-- | :-- |
| When | 2026-12-20, from 10:55 IST |
| Model | Claude Opus 5.5 |
| Branch | `docs/post-merge-cleanup`, from `main` `9aa9458` |
| First commit | `57242ae` (changelog) |
| Last commit | the one that adds this folder |
| Machine | GNOME Shell 46, mutter 46.2, Wayland. Read only: nothing was sent to the Shell |

| File | What it holds |
| :-- | :-- |
| `findings.md` | the answers, what is not known, what was not run |
| `data/notices.txt` | the 321 "Window is oversized" notices against the test script's own time marks |
| `data/assertions.txt` | the 26 Mutter assertions one by one, and the count per day since 2026-11-17 |
| `data/logger.txt` | how the memory logger was started and what it does |
| `data/ci-runs.txt` | the CI and Docs runs of the three merge commits, and the dates on the live site |
