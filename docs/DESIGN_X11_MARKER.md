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
| Several `spawn-at` at once | Every signal names one bus name; the others ignore it |

## How to undo it

Setting: `spawn-at config unset wait.x11_marker`. Code: revert the commits of the branch `feat/x11-marker-gate`; nothing
else depends on them.
