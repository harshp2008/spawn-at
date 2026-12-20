# WINDOW-STATE-LEAK-02: check of the leak fix before publishing it

A second look at the fix of [`window-state-leak-01`](../window-state-leak-01/README.md), before its two
pull requests were opened. Read `findings.md` first.

| Item | Value |
| :-- | :-- |
| When | 2026-12-20, started 10:30 IST |
| Model | Claude Opus 5.5 |
| Machine | the owner's laptop, Ubuntu 24.04, GNOME Shell 46.0, Wayland |
| Branch 1 | `fix/window-state-leak`, first commit `301e1ab`, last commit checked `1dc14f0`, based on `main` `0305097` |
| Branch 2 | `fix/window-state-leak-on-gate`, first commit `f2608af`, last commit checked `bee8d04`, based on `fix/x11-texture-gate` `d5b9464` |
| Live session | read only: file hashes, `ps`, the journal. Nothing was changed |

| File | What it holds |
| :-- | :-- |
| `findings.md` | the verdict, the review, the tests, what is not known |
| `data/checks-window-state-leak.txt` | fmt, clippy and cargo test results on branch 1 |
| `data/checks-window-state-leak-on-gate.txt` | the same on branch 2 |
| `data/node-counts.txt` | the JavaScript test counts on `main` and both branches |
| `data/live-state.txt` | hashes, the Shell's start time, journal counts per boot |
| `data/shell-growth-old-code.tsv` | the full memory log of the last session that ran the old code |
