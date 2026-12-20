# NATIVE-WAYLAND-CHOICE-01: does an app pick Wayland or X11 by itself?

This is step 1 of the test plan in
[`docs/design/native-wayland-launch.md`](../../design/native-wayland-launch.md). spawn-at started each
app and nothing told the app which of the two to use. The results are in `findings.md`.

| Item | Value |
| :-- | :-- |
| When | 2026-12-20, 11:33 to 11:53 IST |
| Where | a private GNOME Shell 46.0 without a screen, on the owner's laptop (Ubuntu 24.04) |
| Model | Claude Opus 5.5 |
| Product code | `d22e7ba`, the same code as `main` `9aa9458` (that commit only adds documents) |
| Branch | `docs/design-native-wayland`, pull request #103 |
| First commit | the one that adds this folder |
| Last commit | the one that adds TEST_LOG 6.47 |

## The batches

The first letter is the part of the plan. `A`: `XDG_SESSION_TYPE=wayland`, as in a normal log-in. `B`:
that variable removed. `C`: checks of the method, with the app forced onto X11. `X`: two extra apps that
the plan does not list.

| Folder | App | Runs |
| :-- | :-- | --: |
| `A-qt5`, `A-qt6`, `A-chrome`, `A-editor`, `A-eog`, `A-code3` | the six apps of part A | 10 each |
| `A-code` | VS Code, first try. Stopped after 1 run because the window did not close. Not in the 60 | 1 |
| `B-qt5`, `B-qt6`, `B-chrome`, `B-code` | the four apps of part B | 5 each |
| `C-xterm`, `C-qt5-forced-x11` | known X11 windows | 2 each |
| `X-ffplay`, `X-firefox` | SDL 2 and Firefox | 5 each |

A batch called `A-code2` was refused before its first run, because the VS Code of `A-code` was still open.
It has no data.

## The files in `data/`

| File | What it holds |
| :-- | :-- |
| `counts.csv` | one line per batch: Wayland, X11, runs with a bad frame, size and place right |
| `runs.csv` | one line per run. `kind_shell` is what GNOME Shell says, `kind_x_side` what the X server saw |
| `<batch>/runs.jsonl` | the test tool's own record of each run |
| `<batch>/ext.log.gz` | the extension's log; `proto=` is the kind of the window |
| `<batch>/probe.jsonl.gz`, `probe-runs.csv` | every painted frame, and the count of bad ones |
| `isolation.log` | the check before and after every batch that the test was cut off from the real session |
| `live-session.txt` | the real session before and after |
| `rig-shell.log.gz` | everything the private Shell printed |
| `tool-change.diff` | the change to the test tool of `exp/x11-flash-05-ds` (`f7f5e06`): a mode without a switch |

In `counts.csv`, `C-xterm` shows 0 right sizes. That is normal: xterm rounds its size to whole letters.
The computer's name was removed from `runs.jsonl`. The window pictures (55 MB with the rest) are not here.
