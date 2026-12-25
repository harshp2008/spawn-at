# Design: the X11 marker (`wait.x11_marker`)

**Status:** built, off by default. Measured in a private GNOME Shell 50.1 only, never in a live session.
Experiment: x11-blank-frame-06 (`docs/experiments/2026-12-23-x11-marker-03.md` on the experiment branch).

## The problem

XWayland gives Mutter a window before its program has drawn anything. If `spawn-at` shows it then, the user sees
an empty frame. The texture gate knows the size of the picture, not whether anyone painted it. A check for
"is it still empty" fails for programs that draw black or clear: they look empty for ever, so every such
window waits for the time limit.

## The idea

Paint something of our own into the hidden window. When it is gone, the program has drawn, whatever it drew.

## Who does what

1. The CLI starts a helper thread with its own X connection (`src/platform/linux/x11_marker/`) and puts its bus name into the
   field `x11_marker` of `WaitForCommit`. Without the field the extension does what it always did.
2. After the resize the extension sends `X11MarkerArm(helper, xid, w, h)` (`assets/gnome/modern/marker.js`).
3. The helper paints 45 patches of 4x4 pixels, only into pixels that are still empty, under a server grab. A patch
   that already holds a drawing is left alone and counts as drawn.
4. It reads the patches again after each change (XDamage). The window is ready when all patches are painted over. If some
   are left, it asks the program to repaint just those (an Expose event, at most 3 times). A window of which only a part
   is drawn has to be quiet for 100 ms, or be drawn 3 times, before that counts as finished.
5. It takes out what is left, checks that nothing is, and calls `X11MarkerReport` with the time of the drawing.
6. The extension shows the window with a picture that XWayland sent after that drawing, never an older one
   (`cleanPicture`: the second picture after it, or the first when the window had been quiet before).

## Rules that came out of the measurements

| Rule | Why |
| :-- | :-- |
| Never trust the first picture after the clean-up | XWayland can have one older picture on its way. Round 2 trusted it, and the noise got on screen in 7 of 120 runs |
| After the clean-up, touch the window and report the whole of it as changed | XWayland 23.2.6 keeps a spare copy of the window that can still hold the marker |
| Ask for a repaint instead of only putting the old pixels back | Six black dots stayed in a finished Qt 5 window |
| Do not show at the time limit without cleaning first | Round 2 did, with the marker still in the window |
| A pixel whose marker value equals the old value proves nothing | About 1 ink pixel in 8. Found by a unit test, not by a run |

## Measured

Release build of this branch before it was put on top of main b6dd398, private headless GNOME Shell 50.1, XWayland 24.1.10, 25 Dec 2026, 40 runs per setup and side
(calculator 80), highest load 2.47. "Empty" is a run with a shown frame that is at least 10% see-through, black or desktop background.
Times are medians from the size request to the first shown frame.

| Setup | Empty, off | Empty, on | Time off | Time on | Added |
| :-- | --: | --: | --: | --: | --: |
| Text editor, after a settings reset | 4 of 40 | 0 of 40 | 95.3 ms | 99.5 ms | 4.2 ms |
| Text editor, one already open | 16 of 40 | 0 of 40 | 29.9 ms | 44.2 ms | 14.3 ms |
| Calculator | 31 of 80 | 0 of 80 | 111.5 ms | 116.2 ms | 4.7 ms |
| Image viewer (eog) | 21 of 40 | 0 of 40 | 32.7 ms | 99.3 ms | 66.6 ms |
| Qt 5 Assistant | 11 of 40 | 0 of 40 | 37.3 ms | 61.8 ms | 24.5 ms |
| Qt 6 Assistant | 14 of 40 | 1 of 40 | 35.9 ms | 61.4 ms | 25.5 ms |
| VS Code | 40 of 40 | 0 of 40 | 32.8 ms | 109.9 ms | 77.1 ms |
| Chrome, first start | 40 of 40 | 0 of 40 | 48.7 ms | 231.9 ms | 183.2 ms |
| Chrome, already running | 29 of 40 | 0 of 40 | 47.1 ms | 59.0 ms | 11.9 ms |
| ffplay, black video | cannot be judged | cannot be judged | 32.0 ms | 107.3 ms | 75.3 ms |
| kitty, clear | cannot be judged | cannot be judged | 33.5 ms | 133.9 ms | 100.4 ms |
| xterm, black | cannot be judged | cannot be judged | 56.6 ms | 127.8 ms | 71.2 ms |

- Every one of the 520 runs with the setting on ended because the program had drawn, none at the time limit.
- Marker on screen: 0 of 320 runs of the test build with a visible marker (the four setups that leaked in round 2, 40 runs each on
  XWayland 24.1.10 and 23.2.6). The faint marker of the shipped build cannot be searched for in a picture.
- Final sizes and places: the same as with the setting off.

## Choices

- **Ink, not noise.** The marker differs from the empty window by at most 1 of 255 per colour, so a trace would not be
  visible. Strong noise is only in test builds (`--features visible-marker`), so that captured frames can be searched for it.
- **Patches, not the whole window.** The whole-window marker found nothing more and added 20.1 ms with Chrome running (patches
  5 to 6 ms).
- **2000 ms limit** (the helper gives up at 1900 ms), as decided by the owner for black and clear programs.
- **Helper in the CLI process, not in the Shell.** Reading window pixels inside the Shell has crashed it (TEST_LOG 6.29).
- **Protocol 8.** An extension at protocol 7 gets no new field; its other functions stay.

## What can go wrong

| Case | What happens |
| :-- | :-- |
| The helper dies or never answers | After 150 ms the texture gate decides, as without the setting. If it dies later, the window is shown at 2000 ms. A trace of ink may stay until the program paints there |
| The window closes while hidden | The wait ends (`gone`) and the batch leaves the window alone |
| The window is smaller than the patches need, or cannot be read | `unsupported`: the texture gate decides |
| The program drew at its old size just before the resize | That drawing counts as drawn. Seen with Qt only: Qt 5 showed its old layout for one frame in 2 of 38 runs, and Qt 6 a black inside for one frame (15 ms) in 1 of 40. Not fixed. Proposed: also put ink into patches that hold a drawing already, so that only a new drawing counts |
| Several `spawn-at` at once | Every signal names one bus name; the others ignore it |

## How to undo it

Setting: `spawn-at config unset wait.x11_marker`. Code: revert the commits of the branch `feat/x11-marker-gate`; nothing
else depends on them.
