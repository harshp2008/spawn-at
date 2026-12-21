# X11 blank frame 02: what is on screen, and does waiting fix it?

Run 2026-12-21 00:58 to 03:50 IST, model Claude Opus 5.5. Private headless GNOME Shell
46.0 with Xwayland 23.2.6 (packages `xwayland 2:23.2.6-1ubuntu0.8`, `libmutter 46.2-1ubuntu0.24.04.18`,
`gtk4 4.14.5`). Branch `fix/x11-blank-frame-wait`. The live session was never touched.

## In short

- When spawn-at resizes an XWayland window, XWayland gives the window a new, empty picture. GNOME can
  show that empty picture before the app has drawn into it. That is the blank frame.
- What the empty picture looks like depends on the app. Qt 5 and the text editor with one window
  already open show solid black. Chrome shows a fully see-through window. The calculator and the
  text editor after its saved size was deleted show their old, smaller picture in a corner, with the
  rest see-through.
- A fixed 60 ms wait after the texture gate removed the blank frame for four of the six app setups
  (from 8 to 13 of 40 runs down to 0 of 40). It cut Chrome already running from 30 to 6 of 40. It did
  almost nothing for Chrome's first start (24 to 21 of 40). It adds about 60 ms to every XWayland
  window.
- With the wait, the calculator ended at the wrong size in 10 of 40 runs, against 6 of 40 without it.
  That may be chance, but the rule set before the run was "no more wrong final sizes". So the wait
  ships **off**. Users can turn it on with `spawn-at config set wait.x11_settle_ms 60`. A later check
  of 80 more calculator runs each found 18 wrong with the wait against 21 without (27 against 28
  over all 120 runs), so the owner may want to turn it on by default. Correction (2026-12-21): this
  line first said 22 without; see the correction in section 5.
- The best real signal is the app's own answer to an X11 sync request sent before the resize. Every
  app answered. A prototype that waited for the answer left 8 of 240 runs blank. But it failed the
  rule: it hit its 250 ms limit in 41 of 240 runs, and it added 185 ms for Chrome's first start.
  Chrome's first start draws so late that no wait for real content can stay under 20 ms extra.
- Correction (2026-12-21, from x11-blank-frame-03): the blank counts on this page come from the
  probe's own blank test. Contact sheets and a stricter pixel test in x11-blank-frame-03 show that
  test misses many bad frames a person would see. These are one black or see-through frame after a
  good one, and the empty window showing the GNOME background colour. In that run main had 99 of 360
  runs blank by the probe, and 231 of 400 by the stricter test. So the counts here are too low,
  above all for main. The comparison between versions on this page was made with the same test, so
  it is not reversed.

## Words used here

- **Blank frame** (or empty frame): a frame where the window is on screen but shows no app content.
- **Old-size frame**: the window shows its whole picture at the old, smaller size.
- **Texture gate**: the existing check that keeps an X11 window hidden until its picture has the
  requested size (CHANGELOG, 0.2.4 Unreleased).
- **Run**: one launch of one app, one size request, one reveal.
- Labels: MEASURED (we ran it, file named), READ (from source code, file and line named), GUESS (our
  reasoning, not tested).

## 1. What is on screen for those frames

The probe extension saves one picture of the window per Shell paint. The `xwatch` tool reads the same
window inside the X server.

- Qt 5 (Qt Assistant) and the warm text editor: the frame is opaque black (every pixel `ff000000`).
  MEASURED, `data/arms-summary.txt` ("looks": black 13 of 13 and 8 of 8 blank runs).
- Chrome: the frame is fully see-through. MEASURED, same file (see-through 13 of 24 first start, 29 of
  30 already running; the rest "partial").
- Calculator and editor with its saved size deleted: the app's old picture at its old size, at the
  bottom left of the new, bigger window. The rest is see-through. MEASURED (looks "partial" 10 of 10 and
  12 of 12). The X-side trace showed the old content arriving as damage `[0,240,822,642]` inside a
  1222x882 window. MEASURED, `trace-T3-editor-reset` (kept in scratch, not committed: 2 MB).
- This last kind was called "see-through" in x11-blank-frame-01. That was wrong; see Corrections.

## 2. Where the frame comes from, step by step

1. spawn-at asks for the new size. XWayland makes a new picture (pixmap) for the window and clears it
   to zero. READ: `hw/xwayland/xwayland-glamor-gbm.c` about line 359 (`glamor_clear_pixmap`),
   `glamor/glamor_fbo.c` lines 245 to 261.
2. The new picture is then filled from what is behind the window, and the old window content is
   copied in at its old size. READ: `composite/compalloc.c` lines 531 to 596 (`compNewPixmap`),
   `composite/compwindow.c` line 489 (`compCopyWindow`).
   - In the X server the new picture was opaque black for the editor, calculator and Qt (10, 10, 10
     and 9 of 10 traced runs) and fully see-through for Chrome (10 and 10 of 10). MEASURED,
     `data/trace-summary.txt`. All of these windows are 32-bit (Qt's 24-bit client sits in a 32-bit
     frame in 5 of 10 runs), so colour depth does not explain the difference. GUESS, not tested:
     Chrome clears its window to transparent before it draws, and the others do not.
   - The calculator and the editor with its saved size deleted then show a later frame with their old
     picture in a corner. That is the old content copied in at its old size.
3. The new picture counts as damage for the whole window, so XWayland sends it to Mutter at once.
   READ: `hw/xwayland/xwayland-screen.c` lines 360 to 395 (`xwl_screen_post_damage`).
4. Mutter freezes commits while it resizes a mapped window and allows them again after its own next
   paint, whether the app has drawn or not. READ: Mutter 46.2 `src/x11/window-x11.c` lines 1438 to
   1446 and `src/compositor/meta-window-actor-x11.c` lines 1303 to 1308. Mutter's own comment says
   it: "On Xwayland, resizing a window will clear the corresponding Wayland buffer to plain solid
   black" (`src/wayland/meta-window-xwayland.c`, `always_update_shape`). In the first traced Qt run:
   resize 193.3 ms, commits allowed 199.1 ms, first real content 212.7 ms. MEASURED, T3 trace.
5. The texture gate only compares sizes. The empty picture already has the new size, so the gate
   opens and the window is shown. READ: `assets/gnome/modern/commit.js` (`waitForTexture`).
6. So the answer to "which component makes the frame": XWayland makes the empty picture, Mutter
   shows it, and our gate lets it through. Our cloak and uncloak timing only decides whether the
   empty picture is still there at the reveal.

Timing in the X server (MEASURED, 10 runs per cell, `data/trace-summary.txt`), ms after the resize
request, median [lowest to highest]:

| App setup | First real content | Shown (reveal) | Reveal before content |
| :-- | --: | --: | --: |
| Editor, saved size deleted | 101.5 [74.6 to 170.9] | 125.5 | 0 of 10 |
| Editor, one already open | 17.6 [10.9 to 22.5] | 18.6 | 4 of 10 |
| Calculator | 91.8 [79.0 to 102.2] | 98.5 | 2 of 10 |
| Qt 5 | 12.1 [3.5 to 43.9] | 13.5 | 4 of 10 |
| Chrome, first start | 226.8 [175.3 to 496.7] | 42.9 | 10 of 10 |
| Chrome, already running | 57.1 [34.9 to 117.8] | 49.4 | 8 of 10 |

An empty picture followed the resize in 59 of 60 traced runs.

## 3. Why Chrome's first start draws so late

10 first starts of Chrome with main's extension. A read-only poller noted when each new Chrome
process started (10 ms steps). MEASURED, `data/chrome-cold-timeline.txt`. Median ms relative to our
size request, lowest to highest in brackets:

| Step | ms |
| :-- | --: |
| Browser process starts | -464.8 [-1437.2 to -390.7] |
| GPU process starts | -299.8 [-408.8 to -227.2] |
| First page (renderer) process starts | -155.6 [-194.0 to -130.7] |
| Window appears (map) | -42.9 [-81.4 to -22.6] |
| spawn-at shows it (reveal) | +64.5 [+29.4 to +90.5] |
| First real content in the X server | +297.8 [+254.4 to +703.7] |

So Chrome maps its window about 340 ms before it has drawn anything into it. Every startup step
comes before our request; the first picture comes long after. GUESS: Chrome's first frame waits for
its startup (GPU process, then the page process, then the first page frame), not for our resize. We
did not launch Chrome without a resize with the X trace running, so this is not proven.

What it means for users: any wait that waits for Chrome's real content holds a first-start Chrome
window for about 300 ms. A fixed 60 ms wait cannot cover it (21 of 40 still blank).

## 4. Without spawn-at

6 launches each of the editor, calculator and Chrome with no spawn-at, under GNOME's own fade-in.
Inconclusive. The first frames the probe saved were flat blue (`2,60,136`) or near-black for all
three apps, then content. We could not tell whether that blue is the desktop seen through an empty
window or something the probe adds, so these frames are not counted. MEASURED pictures,
`data/plain-control.txt`; the reading is open. The Qt launches failed (the app exited at once).

## 5. The three versions compared

40 runs per app setup and version (two rounds of 20, taken in turns: main, wait, answer, then answer,
wait, main). Sizes: editor 1100x760 and 1100x761, calculator 900x700 and 900x701, Qt 700x500 and
1000x700, Chrome 700x480 and 1200x800. Chrome ran with `--password-store=basic` so no keyring dialog
could open. "Shown" is the first visible frame after the size request, median. MEASURED,
`data/arms-summary.txt`, `data/runs-arms.csv`.

Runs with a blank frame, of 40:

| App setup | main | 60 ms wait | sync answer |
| :-- | --: | --: | --: |
| Editor, saved size deleted | 12 | 0 | 2 |
| Editor, one already open | 8 | 0 | 0 |
| Calculator | 10 | 0 | 4 |
| Qt 5 | 13 | 0 | 0 |
| Chrome, first start | 24 | 21 | 2 |
| Chrome, already running | 30 | 6 | 0 |
| All | 97 of 240 | 27 of 240 | 8 of 240 |

Time until shown, median ms (added to main in brackets):

| App setup | main | 60 ms wait | sync answer |
| :-- | --: | --: | --: |
| Editor, saved size deleted | 159.3 | 203.6 (+44.2) | 148.6 (-10.8) |
| Editor, one already open | 25.6 | 88.2 (+62.6) | 222.2 (+196.5) |
| Calculator | 117.8 | 204.9 (+87.1) | 107.5 (-10.3) |
| Qt 5 | 21.6 | 79.5 (+57.9) | 59.6 (+38.0) |
| Chrome, first start | 39.0 | 100.8 (+61.7) | 224.4 (+185.3) |
| Chrome, already running | 46.8 | 102.8 (+56.0) | 76.6 (+29.8) |

Other counts, of 40 per cell:

- Old-size frames: main 1 (editor, saved size deleted) and 2 (calculator); 0 for both other versions.
- Wrong final size: only the calculator, main 6, wait 10, answer 8. Each one is the calculator
  shrinking itself back to 360x492. Fisher's exact test for 6 against 10: p = 0.40.
- Texture gate hit its 250 ms cap: main 5, wait 7, answer 8 runs in all. The gate runs before the
  wait, so the wait cannot cause a cap in its own run. GUESS: this is noise.
- The answer version hit its own 250 ms limit in 41 runs: 20 editor one already open, 14 Qt, 4 editor
  saved size deleted, 3 Chrome first start.

Extra calculator check, made after these results to see whether 10 against 6 is real. It does not
change the decision, which follows the rule set before the run. 80 more runs each, in turns
(`data/calc-check.txt`): wrong final size main 21 of 80, wait 18 of 80. Blank: main 23 of 80, wait 1
of 80. Old-size: main 6, wait 1. Over all 120 runs: wrong final size main 27, wait 28. So the wait
shows no clear sign of causing wrong sizes; the calculator's own shrink varies from session to session. The owner can
decide to turn the wait on by default with this.

Correction (2026-12-21): this paragraph first said main 22 of 80 and "28 wrong sizes each" over 120
runs. Both came from adding up size lists by hand, and the main cell `M5` was read as 13 wrong when
its `runs.jsonl` holds 12. Recounted from the raw files: main 21 of 80 (9 and 12), wait 18 of 80 (7
and 11); over 120 runs main 27 (6 + 21), wait 28 (10 + 18). `data/calc-check.txt` was also missing
until this correction (the command that wrote it was blocked by a safety hook and the rerun left it
out); it now holds the per-cell recount.

## 6. The success rule (set before the run)

At most 2 of 40 blank runs per app setup, no new old-size frames, no more wrong final sizes, no new
250 ms cap hits, and under 20 ms median extra time for a real fix (the 60 ms wait is exempt from the
time limit).

60 ms wait:
- blank at most 2 of 40: met for 4 of 6 setups; not met for Chrome first start (21) and already
  running (6).
- no new old-size frames: met (0).
- no more wrong final sizes: not met, calculator 10 against 6.
- Owner's rule: "if it measures worse than main on any app, leave it off by default". It measured
  worse on the calculator's final size, so it is off by default.

Sync answer (the real-fix candidate):
- blank at most 2 of 40: not met for the calculator (4).
- no new cap hits: not met (41 runs hit its limit).
- under 20 ms extra: not met (editor one already open +196.5, Chrome first start +185.3, Qt +38.0,
  Chrome already running +29.8).
- Not shipped. It also needs an X11 connection outside the Shell (the CLI could hold one), which is a
  bigger change.

Why the answer version hit its limit (MEASURED, `data/sync-answers.txt`): every window that was
resized after our request answered (all of them, in every cell). The windows that hit the limit were
windows that already had the right size when the request went out, so no resize followed. They
answered seconds later or never: editor one already open 11 per round, Qt 7 per round. GUESS: the app
answers with its next paint, and without a resize nothing makes it paint soon.

## 7. What shipped

- New setting `wait.x11_settle_ms`, whole milliseconds 0 to 500, default 0 (off). When set, the
  extension waits that long after the texture gate for X11 and XWayland windows that `spawn` resizes.
  Native Wayland windows never wait; `wait.strategy legacy` turns it off too. With nothing set, the
  bytes sent to the extension are the same as before (tested).
- To undo it: revert the commit named in README.md.

## 8. Dead ends

- Waiting for Mutter's `thawed` signal: replayed on 240 recorded runs, it still left 17 of 40 blank for
  the editor with the saved size deleted, 4 editor one already open, 14 calculator and 6 Qt, and
  Chrome never sends it (0 of 80). MEASURED earlier in this run on the main runs of
  x11-blank-frame-01; the output was printed and not saved (the throwaway script is in `scratch/`).
- The texture gate's size check: cannot tell an empty picture from a drawn one (section 2, step 5).
- The sync answer as a ready signal under the rule's limits: see section 6.
- Reading pixels in the Shell: ruled out by the owner (it froze the Shell for up to 959 ms in
  x11-blank-frame-01). Not used here in any shipped code; only the probe extension of the private test
  Shell reads pixels.

## 9. Not run

- Real GNOME on Xorg (to be tested later on the old laptop). Under Xorg there is no XWayland, so steps
  1 to 3 of section 2 may not happen at all. GUESS.
- A real screen and the live session (rules).
- Other GNOME and Mutter versions; the GNOME 42 to 44 copy of the extension (it has no texture gate,
  and the new setting does nothing there).
- Apps other than the text editor, calculator, Qt Assistant and Chrome.
- A fix inside XWayland or Mutter (not ours to change).

## 10. Not sure

- Whether 10 against 6 wrong calculator sizes is a real effect of the wait.
- Why the windows that were not resized answered late (section 6, GUESS).
- Why Chrome's empty picture is see-through and the others' black (section 2, GUESS).
- Whether GNOME shows such frames without spawn-at (section 4).
- Why Chrome's first start draws late (section 3, GUESS).

## Corrections

- This page (2026-12-21, later): the blank counts undercount what a person sees; see the dated line
  under "In short" and `docs/evidence/x11-blank-frame-03/`.
- This page (2026-12-21): the extra calculator check first said main 22 of 80 wrong final sizes and
  28 each over 120 runs. Recounted from the raw run files: main 21 of 80, wait 18 of 80; 27 and 28
  over 120. Section 5 has the details. `data/calc-check.txt` was added then.
- x11-blank-frame-01 (PR #105) said the blank frames of the calculator and of the editor with its
  saved size deleted were "see-through". They are the app's old picture in a corner, the rest
  see-through. Fixed on that branch with a dated line.
- x11-blank-frame-01's Chrome counts (29 and 19 of 40 blank on main, 7 of 40 with the pixel check, the
  "half see-through" frames and the fade-in GUESS) are not reliable. A "Choose password for new
  keyring" dialog was open on the private screen in those runs and dimmed it. Fixed on that branch with
  a dated line; this run measured Chrome again with the dialog prevented.
- x11-flash-05 finding 5 and TEST_LOG 6.34 said or implied the sync counter is no use to spawn-at. A
  request sent before the resize is answered (10 of 10 traced runs in each of six cells). Dated lines
  added on both pages.
- This run's main numbers disagree with x11-blank-frame-01 for Qt 5 (13 against 24 of 40) and the warm
  editor (8 against 4). Same rig and sizes, a different session. Both pages say so.
