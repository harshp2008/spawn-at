# QT-WAYLAND-SIZE-01: why Qt windows sometimes keep their old size on Wayland

A Qt app started with `spawn-at spawn --size ...` as a native Wayland window sometimes ended at the size
it had saved earlier, in the place for that small size. This run looked for the cause, changed the
extension, and measured before and after. The results are in `findings.md`.

| Item | Value |
| :-- | :-- |
| When | 2026-12-20, 12:10 to 13:23 and 16:19 to 16:36 IST |
| Where | a private GNOME Shell 46.0 without a screen, on the owner's laptop (Ubuntu 24.04) |
| Model | Claude Opus 5.5 |
| Apps | Qt Assistant for Qt 5.15.13 and for Qt 6.4.2, `gnome-text-editor`, `eog`, Chrome |
| Code before | `main` `9aa9458` |
| Branch | `fix/qt-wayland-size` |
| First commit | the one that changes the two extension copies |
| Last commit | the one that adds TEST_LOG 6.48 |

## How the saved size was reset

Qt Assistant keeps its window size in a help-collection file in its data folder. The app was opened at a
known size once and closed, and a copy of the folder was kept. Before every run a small script put that
copy back, so every run of a batch started from the same saved size. In the earlier run
(`native-wayland-choice-01`) nothing was reset: the saved size was whatever the run before had left.

## The batches

The first part of the name is the state of the code.

| Prefix | Code |
| :-- | :-- |
| `S`, `D` | before. First looks, and `D-*-trace` with the app's own Wayland messages recorded |
| `B` | before: the full set |
| `F` | first version of the fix (ask for the same size again). It did not work and was stopped |
| `E` | the first version again, with the Wayland messages recorded, to see why |
| `G` | second version, the one in this branch: the full set again |
| `K` | Chrome only, 10 runs each, back to back: old code, new, new, old |

The full set, the same for `B` and `G`:

| Batch | App | Saved size | Asked for | Runs |
| :-- | :-- | :-- | :-- | --: |
| `qt5-grow`, `qt6-grow` | Qt Assistant | 700x500 | 1100x760 | 45 each |
| `qt5-mixed`, `qt6-mixed` | Qt Assistant | 700x900 | 1100x760 | 15 each |
| `qt5-same`, `qt6-same` | Qt Assistant | 1100x760 | 1100x760 | 10 each |
| `qt5-shrink`, `qt6-shrink` | Qt Assistant | 1400x900 | 1100x760 | 10 each |
| `editor`, `eog` | GTK 4 and GTK 3 | not reset | 700x500 and 1100x760 | 16 each |
| `chrome` | Chrome | not reset | 700x500 and 1100x760 | 10 |

## The files in `data/`

| File | What it holds |
| :-- | :-- |
| `counts.csv` | one line per batch |
| `runs.csv` | one line per run: size when asked, size when the wait ended, final size, times, repairs |
| `<batch>/runs.jsonl` | the test tool's own record of each run |
| `<batch>/ext.log.gz` | the extension's log |
| `<batch>/probe.jsonl.gz`, `probe-runs.csv` | every painted frame, and the count of bad ones |
| `wayland-messages.csv` | one line per recorded app: what it sent and whether the window got stuck |
| `wayland-messages-*.txt` | the resize part of four recordings: good, stuck, retry failed, retry worked |
| `isolation.log` | the check before and after every batch that the test was cut off from the real session |
| `live-session.txt` | the real session before and after |
| `rig-shell*.log.gz` | everything the private Shells printed |
| `tool-change.diff` | the two switches added to the test tool for this run |

The computer's name was removed from `runs.jsonl`. The window pictures are not here.
