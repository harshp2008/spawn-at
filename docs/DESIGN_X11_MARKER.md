# Design: the X11 marker (`wait.x11_marker`)

**Status:** built, off by default, not released. Measured in a private GNOME Shell 50.1 only, never in a live session or on
the real screen. Numbers below are for commit `7eaf862` of this branch; a later version may change them.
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
3. The helper paints 45 patches of 4x4 pixels under a server grab. Since zero-flash-06 it also marks patches that already
   hold a drawing (step 1, commit 24b9c75): only a drawing made after the marker counts. Before, such a patch was left
   alone and counted as drawn (fault G).
4. It reads the patches again after each change (XDamage). The marker is covered when all patches are painted over. If some
   are left, it asks the program to repaint just those (an Expose event, at most 3 times). A window of which only a part
   is drawn has to be quiet for 100 ms, or be drawn 3 times, before that counts as finished.
   A covered marker is not yet a finished picture (zero-flash-06):
   - Step 2 (61b2f94): if the window held a drawing when marked and the program covers the marker with exactly that old
     picture again (Chromium sends its old frame once more after a resize), the helper marks again and waits up to 150 ms
     (`STALE_MS`) for a new drawing.
   - Steps 4 to 6 (effc464, 80bec81, ba1bcc7): a 32-bit window whose `_NET_WM_OPAQUE_REGION` leaves out rounded corners
     (Chromium, Electron) must be see-through at those corners. An opaque corner means content laid out for a larger
     size, cut down. A region larger than the window was made for another size. Either is waited for at most 300 ms
     (`SHAPE_MAX_MS`). A 32-bit window with no such shape (Chrome's first start: no region; GTK 4.22: a plain rectangle)
     gets no extra wait. A window that is not 32-bit (Qt, Xt, SDL) must have drawn nothing over 2% or more of it
     (`LARGE_SHARE`) for 40 ms (`QUIET_MS`), counted from when the helper saw the cover, at most 100 ms
     (`QUIET_MAX_MS`) after it.
5. It takes out what is left, checks that nothing is, and calls `X11MarkerReport` with the time of the drawing.
6. The extension shows the window with a picture that XWayland sent after that drawing, never an older one
   (`cleanPicture`: the second picture after it, or the first when the window had been quiet before).

## Why it works: what XWayland and Mutter do

Each rule below is something we read in the XWayland or Mutter source and then measured. If one of them changes in a
later XWayland, the marker can be wrong.

- **XWayland keeps every X11 window in a picture of its own** (composite redirect). The helper can read and write that
  picture with ordinary X requests (`GetImage`, `PutImage`), as any X client can. The program never sees our patches
  unless it reads its own window back, which programs do not do.
- **X tells us about every drawing** through the Damage extension. The helper asks for one event per drawing request
  (`ReportLevel::RawRectangles` in `adopt()`), each with the server's time. A drawing made of several requests within
  1 ms counts as one (`ONE_DRAW_MS`). The first version asked for one event per "became damaged", and X then stays
  silent until the helper answers: a drawing made in that gap had no time, and a picture from before it was shown
  (fault F, 2 of 160 Qt 6 runs).
- **A framed window is a 24-bit window inside a 32-bit frame.** X copies the program's picture into the frame only when
  it is next idle, and only that copy damages the frame. The helper therefore reads the frame window itself (`look()`),
  which makes X do the pending copy first. Reading the frame's named pixmap gave the picture from before the copy in 151
  of 160 runs.
- **XWayland sends Mutter a new picture only after Mutter has drawn the last one** (`xwl_screen_post_damage`). So at most
  one older picture is on its way when the program draws. The extension waits for the second picture after the drawing,
  or the first if the window had been quiet for 25 ms before (`cleanPicture` in `marker.js`).
- **XWayland 23.2.x keeps spare copies of a window and updates them only where it was damaged.** After a program shows
  its own buffer (Chrome, GTK 4), a spare copy can still hold our marker. After the clean-up the helper copies one pixel
  onto itself under a server grab and reports the whole window as damaged (`kick()`), which refreshes every copy.
  XWayland 24.1.10 does not keep such copies.
- **A program that leaves part of the window empty can be asked to draw it.** An Expose event for the left-over patches
  (`ask()`) made programs repaint them in 38 of 44 runs, 27 of 44 without.

The helper runs inside the `spawn-at` process, not in GNOME Shell: reading window pixels inside the Shell crashed it
(TEST_LOG 6.29). The extension and the helper talk over D-Bus: `X11MarkerArm` from the extension, `X11MarkerReport` back.

## What failed on the way

All on OLD-LAPTOP, private GNOME Shell 50.1. Full story: `docs/experiments/2026-12-23-x11-marker-03.md` on the
experiment branch.

| Step | Result |
| :-- | :-- |
| Round 2 (21 Dec): noise written, restored before the reveal | Marker on screen in 7 of 120 runs. Dropped then |
| Cycle 2: wait for the second picture after the clean-up | 2 leaks in 240 runs |
| Cycle 3: refresh the spare copies (`kick`) | 0 leaks in 320, but 3 of 40 editor runs had a bad first frame |
| Cycle 4: ink instead of noise, limit 1000 ms | 0 leaks in 320, failed the rule: Chrome first start 5 of 40 bad, +48 ms with Chrome running |
| Cycle 5: ask for a repaint (Expose) | left-over patches repainted in 38 of 44 runs |
| Cycle 6: show the program's own picture at once | 0 leaks in 320, passed the rule |
| Built version cd41899 | Qt 6 black inside for one frame in 2 of 44 runs: fault F, fixed in ef1ee7b and 7eaf862 |
| Whole window instead of patches | 0 leaks, but +20.1 ms with Chrome running, over the limit of 20 |

## Rules that came out of the measurements

| Rule | Why |
| :-- | :-- |
| Never trust the first picture after the clean-up | XWayland can have one older picture on its way. Round 2 trusted it, and the noise got on screen in 7 of 120 runs |
| After the clean-up, touch the window and report the whole of it as changed | XWayland 23.2.6 keeps a spare copy of the window that can still hold the marker |
| Ask for a repaint instead of only putting the old pixels back | Six black dots stayed in a finished Qt 5 window |
| Do not show at the time limit without cleaning first | Round 2 did, with the marker still in the window |
| A pixel whose marker value equals the old value proves nothing | About 1 ink pixel in 8. Found by a unit test, not by a run |
| Mark patches that already hold a drawing too | A drawing from before the resize counted as drawn (fault G) |
| A covered marker can still hide a picture for the old size | 26 of 30 traced runs had an empty window when marked, and still showed the old layout: the program's first drawing was made for the size it believed it had (zero-flash-06, run k921) |
| Do not wait for the sync counter | Mutter 50 sends no `_NET_WM_SYNC_REQUEST` for spawn-at's resize: the counter stayed 0 in 50 of 50 traced runs |
| The opaque region switching size does not mean the next drawing is right | VS Code switched its region 54 ms before it drew the old layout once more (zero-flash-06, run T932 run 17) |

## Measured

Release build of commit `7eaf862` (setting on) against main `b6dd398` (setting absent), private headless GNOME Shell 50.1,
XWayland 24.1.10, OLD-LAPTOP, 25 Dec 2026, quiet laptop (highest load 3.7). 40 runs per setup and side, calculator 80, Qt
160 with the setting on. Measured with in-compositor capture, not on the real screen. "Bad" means the empty test (a shown
frame at least 10% see-through, black or desktop colour) or the per-pixel test (a shown frame that differs from the
settled window) found something; both are explained in `docs/FLASH_DETECTION.md`. Times are medians from the size
request to the first shown frame.

| Setup | Bad, off | Bad, on | Time off | Time on | Added |
| :-- | --: | --: | --: | --: | --: |
| Text editor, after a settings reset | 5 of 40 | 0 of 40 | 96.8 ms | 100.5 ms | 3.7 ms |
| Text editor, one already open | 17 of 40 | 0 of 40 | 30.6 ms | 41.5 ms | 10.9 ms |
| Calculator | 31 of 80 | 1 of 80 (focus ring) | 112.7 ms | 117.8 ms | 5.1 ms |
| Image viewer (eog) | 21 of 40 | 0 of 40 | 33.0 ms | 99.8 ms | 66.8 ms |
| Qt 5 Assistant | 25 of 40 | 50 of 160 (old layout) | 33.2 ms | 59.6 ms | 26.4 ms |
| Qt 6 Assistant | 37 of 40 | 34 of 160 (old layout) | 38.5 ms | 64.0 ms | 25.5 ms |
| VS Code | 39 of 40 | 9 of 40 (focus) | 33.0 ms | 117.0 ms | 84.0 ms |
| Chrome, first start | 40 of 40 | 0 of 40 | 48.0 ms | 234.1 ms | 186.1 ms |
| Chrome, already running | 30 of 40 | 1 of 40 (focus) | 48.0 ms | 63.9 ms | 15.9 ms |
| ffplay, black video | 0 of 40 | 0 of 40 | 31.8 ms | 124.1 ms | 92.3 ms |
| kitty, clear | 40 of 40 | 0 of 40 | 36.0 ms | 170.3 ms | 134.3 ms |
| xterm, black | 0 of 40 | 0 of 40 | 57.3 ms | 128.0 ms | 70.7 ms |

- With the setting on, no run showed an empty, black or see-through frame, and no run showed our marker (0 of 400 with the
  visible test build: 240 on XWayland 24.1.10, 160 on 23.2.6).
- "Focus": title buttons, corners, toolbar icons or a focus ring change colour when the window gets focus. Checked by eye.
- "Old layout": Qt shows one or two frames laid out for another window size (panels moved by 2 to 30 px, up to 8.4% of
  the window), then the right one. See fault G below. The empty test passed every one of these runs.
- Every one of the 1160 runs with the setting on ended because the program had drawn, none at the time limit.
- Final sizes and places: the same as with the setting off.

### On a busy laptop

Same two builds, 20 runs per setup and side, while the same private Shell ran Chrome with 3 animated tabs, an editable
text window, the file manager, a 30 fps video, 4 busy loops and 1 GiB of held memory. Load average (1 minute) at the
runs: median 6.61, highest 10.75, on 8 threads. `spawn.window_timeout_ms` was 10000 on both sides.

| Setup | Bad, off | Bad, on | Added |
| :-- | --: | --: | --: |
| Text editor, one already open | 0 of 20 | 0 of 20 | -2.8 ms |
| Image viewer (eog) | 20 of 20 | 0 of 20 | 68.1 ms |
| Qt 5 Assistant | 20 of 20 | 13 of 20 (old layout) | 41.2 ms |
| Qt 6 Assistant | 20 of 20 | 15 of 20 (old layout) | 44.3 ms |
| VS Code | 20 of 20 | 0 of 20 | 191.6 ms |
| Chrome, first start | 20 of 20 | 0 of 20 | 436.6 ms |
| Chrome, already running | 20 of 20 | 0 of 20 | 94.1 ms |
| kitty, clear | 18 of 20 | 0 of 20 | 239.5 ms |

- All 160 runs with the setting on ended because the program had drawn.
- Fault G is worse under load: 28 of 40 Qt runs against 84 of 320 quiet. The busy Qt frames were not looked at by eye.
- With the default `spawn.window_timeout_ms` of 2000, VS Code's window came too late under this load and spawn-at did not
  place it at all (with the setting off; the first try stopped there). This is not caused by the marker.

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
| Fault G: the program shows a picture laid out for another size | Fixed for idle runs in zero-flash-06 (steps 1 to 6 above). Before (base `d167a03`, idle, 40 runs per app, in-compositor capture on the old laptop): Qt 5 5 of 40, Qt 6 17 of 40, VS Code 3 of 40. With `ba1bcc7`: 0 of 40 each, 0 of 480 over 12 apps. Cost (median): Qt +45 to +49 ms, eog +19, VS Code +10, Chrome running +8, the rest 0 to +6. Busy laptop: see the record. (Before this run: Qt 5 50 of 160, Qt 6 34 of 160 for `7eaf862`.) |
| A correct Chrome window held by the shape rule (bug 6) | 1 of 80 Chrome-running runs waited 218 ms after Chrome's drawing; its frames were fine. Not traced yet |
| The helper's answer reaches the Shell after 150 ms (bug 5) | The texture gate decides, and an empty frame can show. 2 of 30 runs at load 7 to 16 with the private Shell at nice 19; 0 of 600 under the fixed busy load of 6.55 |
| Programs that change their own content after the first picture | Not a spawn-at frame, but the per-pixel test counts it: Qt Assistant's contents tree row (Qt 5, 1 of 40 with `ba1bcc7`, 11 of 40 before) and the calculator's caret and focus ring (2 of 80) |
| Fault F (fixed): the time of the drawing was reported too early | Two causes, both fixed: one event per drawing (ef1ee7b) and reading the frame window (7eaf862). Before: Qt 6 black for one frame in 2 of 44 runs; after: 0 black or empty frames in 400 Qt runs |
| Several `spawn-at` at once | Every signal names one bus name; the others ignore it |

## How to undo it

Setting: `spawn-at config unset wait.x11_marker`. Code: revert the commits of the branch `feat/x11-marker-gate`; nothing
else depends on them. The zero-flash-06 steps can be undone one at a time, newest first: `ba1bcc7`, `80bec81`,
`effc464`, `732e3f2`, `61b2f94`, `24b9c75` (branch `spawn-at-zero-flash`). Each touches only
`src/platform/linux/x11_marker/`.
