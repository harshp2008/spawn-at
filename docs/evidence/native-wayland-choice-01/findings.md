# Findings: which apps pick Wayland by themselves

2026-12-20. **MEASURED** = run here, file named. **READ** = from code or documents. **GUESS** = not tested.

## The answer

In a normal log-in, all six apps of the plan picked Wayland by themselves: **60 of 60 runs**, with a bad
frame in 0 of 60. So the planned feature would change nothing for them. One extra app, `ffplay`, picked
X11 in 5 of 5 runs.

## Part A: a normal log-in (MEASURED, `data/counts.csv`)

| App | Runs | Wayland | X11 | Runs with a bad frame | Right size and place |
| :-- | --: | --: | --: | --: | --: |
| Qt 5 Assistant | 10 | 10 | 0 | 0 | 9 |
| Qt 6 Assistant | 10 | 10 | 0 | 0 | 8 |
| Chrome 159 | 10 | 10 | 0 | 0 | 10 |
| VS Code 1.138 (Electron 42) | 10 | 10 | 0 | 0 | 10 |
| GNOME Text Editor (GTK 4) | 10 | 10 | 0 | 0 | 10 |
| eog (GTK 3) | 10 | 10 | 0 | 0 | 10 |
| **Total** | **60** | **60** | **0** | **0** | **57** |

Each app had 5 runs at 700x500 and 5 at 1100x760. The stopped first try of VS Code was also a Wayland
window (1 of 1); it is not in the table.

## Part B: `XDG_SESSION_TYPE` removed (MEASURED)

This variable tells an app whether the session is Wayland or X11. 5 runs each at 700x500.

| App | Runs | Wayland | X11 | Runs with a bad frame |
| :-- | --: | --: | --: | --: |
| Qt 5 Assistant | 5 | 0 | 5 | 4 |
| Qt 6 Assistant | 5 | 5 | 0 | 0 |
| Chrome 159 | 5 | 0 | 5 | 3 |
| VS Code 1.138 | 5 | 0 | 5 | 0 |

The bad frames were blank frames at the right size. Chrome's lasted up to 161 ms, Qt 5's up to 11 ms. All
20 windows had the right size and place. So one missing variable is enough to bring the black flash back.

## Extra apps, not in the plan (MEASURED)

The task named Firefox and SDL, but the plan does not list them. They got 5 runs each at 700x500 in a
normal log-in and are counted apart.

| App | Runs | Wayland | X11 | Runs with a bad frame |
| :-- | --: | --: | --: | --: |
| `ffplay` (SDL 2.30) | 5 | 0 | 5 | 2 (up to 13 ms) |
| Firefox 158, started without its snap wrapper | 5 | 5 | 0 | 0 |

The Firefox snap itself was not run. It cannot reach the test session, and it would write into the real
home folder. The same program file was started directly, with an empty profile. The snap may differ.

## How the kind of window was read, and why to trust it

- **Main source:** GNOME Shell's own answer for the window (`get_client_type()`), printed by the extension
  as `proto=Wayland` or `proto=XWayland`. The Shell draws the window, so it knows.
- **Second source:** a watcher on the private X server. An X11 window must appear there with the app's
  process number. Both sources agree in 95 of 95 runs (`data/runs.csv`).
- **Checked on known windows:** xterm and Qt 5 forced onto X11 gave X11 in 4 of 4 runs.
- **`xlsclients` is not enough.** It listed the Qt 5, Chrome and VS Code windows of part B, but missed
  `ffplay` in 5 of 5 runs. The design's "step 0" uses that command, so it can miss SDL apps.

## Bugs found

**1. Qt on Wayland sometimes keeps its old size.** Qt Assistant opens at the size it had last time. When
it opened at 700x500 and spawn-at asked for 1100x760, 3 of 5 runs went wrong (Qt 5: 1 of 2, Qt 6: 2 of 3).

- After 250 ms spawn-at stopped waiting, and GNOME Shell still called the window 700x500. Its picture was
  already 1100x760 (MEASURED, `A-qt5/ext.log.gz`, window 125582388).
- spawn-at then placed it as a 700x500 window, at 1196,556. A picture of 1100x760 at that point
  would reach past the right and bottom edges of the screen (GUESS, no screenshot was looked at).
- It is not new. Older files show it for Qt 5 on Wayland in 5 of 40 runs at 1000x700: `x11-flash-02`
  2 of 10 and 2 of 10, `x11-flash-03` 1 of 10, `x11-flash-05` 0 of 10. Nobody had written it down as a bug.
- The bad-frame count does not see it, because that count compares each frame with the final one.
- The cause is not known.
- Added 2026-12-21: a later run the same day found the cause and has a fix, in pull request #104
  (`qt-wayland-size-01`). This page says what was known when it was written.

**2. VS Code does not close in the test session.** In 14 of 16 runs two close requests were not enough.
In the 13 of them that the tool handled, it ended VS Code by its own process number. Run 03 saw the same.
Whether this happens on a real desktop was not tested.

## What this means

- **By the plan's rule: drop the feature.** The rule says to abandon it if all 60 runs of part A are Wayland.
- **`ffplay` is the exception.** The switch `SDL_VIDEODRIVER=wayland` in front of the command may help, without
  new code (READ: SDL's documentation; not run).
- **Part B:** the plan says that the better fix is then a warning about the missing variable.
- Forcing more Qt windows onto Wayland would also bring more cases of bug 1.

## Corrections

- The design said that the installed Qt 5 "should" pick Wayland (READ). It does, 10 of 10 (MEASURED).
- The design counted Qt 5 on Wayland as 0 bad of 40. That is right for bad frames, but it did not say that
  the size can be wrong. Bug 1 adds that.

## Not run

- Step 2 of the plan. No flag was built.
- A real screen, a busy computer, other GNOME versions, other Linux systems.
- An app that is already open and gets a second window.
- The Firefox snap, SDL 3, Java, and the apps that can only do X11.
- `ffplay` and Firefox at 1100x760, or without `XDG_SESSION_TYPE`.
- `SDL_VIDEODRIVER=wayland` with `ffplay`.

## Not sure

- How often a real start lacks `XDG_SESSION_TYPE`. The owner's log-in has it, also for services of the
  user (MEASURED, `systemctl --user show-environment`). Start from `cron` or over `ssh` may not (GUESS).
- 0 bad of 60 does not mean never. The true rate is most likely below 5%.
- Chrome and VS Code ran with a fresh profile and `--no-sandbox`. That should not change the choice (GUESS).
