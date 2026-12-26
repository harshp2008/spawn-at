# flash-detector-01: findings

Run on OLD-LAPTOP (ASUS VivoBook X521FL, Intel Core i7-10510U, 4 cores, 8 threads, 7.1 GiB), 2026-12-26
04:22 to 07:55 IST, by Claude Opus 5.5. Software only: it judges pictures that were captured on
2026-12-25 inside a private headless GNOME Shell 50.1 (XWayland 24.1.10). Nothing here was seen on a real
screen.

## The answer

The flash test of record 6.55 is mostly right, but not everywhere.

- It got 1575 of 1600 runs right (MEASURED, `data/runs.csv`, column `verdict` against `truth`).
- **Misses: 16 runs.** ffplay on main, 15 of 40 quiet runs, and kitty on main, 1 of 20 busy runs, showed a
  title bar that was not drawn yet (desktop blue or see-through) or drawn at the old width. The test passed them
  because it skips the top 46 px of every window, and because it does not run its empty test on apps that draw
  black or clear. 6.55 published "main ffplay 0 of 40"; the true count is 15 of 40.
- **False alarms: 9 runs.** Qt 6 with the built version, 8 runs (4 of 160 quiet, 4 of 20 busy): its labels are
  grey for one frame because the window is not active yet, and a status text is shown and then cleared by the
  app. Calculator with the built version, 1 run: the text caret blinks at a place the test did not know about.
- **Labels that were wrong in 6.55, not counts.** VS Code (9 of 40) and Chrome already running (1 of 40) with
  the built version were called "focus changes". They are not: their window buttons, and Chrome's star, profile
  and menu icons, are missing in the first one or two frames and appear later. That is a small real flash (a
  half-drawn frame). The counts stay; the explanation changes.
- The revised rule (`v3` in the scripts, below) finds all 16 misses, and 2 of the 9 false alarms go away, with
  no new false alarm in the 1600 runs (1593 of 1600 right). On planted flashes it finds everything the original
  finds, and also title bars drawn black or white, faint changes, and black or old-layout frames of black apps.

What this means for someone using spawn-at: the built version's flash counts in 6.55 stand (it still shows
Qt laid out for another size, and small half-drawn frames in VS Code and Chrome). main (the released rule)
flashes a little more than 6.55 said, because ffplay's title bar flashes too.

## What was checked

The pictures of cycle 7 of `x11-blank-frame-06`, the same files that gave the published counts:

| Set | Runs | Version | Rounds |
| :-- | --: | :-- | :-- |
| quiet, main | 520 | `main` `b6dd398` (the released X11 rule) | 711 to 714, 721 to 724 |
| quiet, built | 760 | `7eaf862`, `wait.x11_marker` on | 711 to 714, 721 to 724, 741 to 746 (Qt) |
| busy, main | 160 | as above | 753, 754 |
| busy, built | 160 | as above | 753, 754 |

The original scripts were run again on a copy of these files and gave exactly the published tables (the
per-pixel table, the empty test and both verdict tables; `diff` empty). So every number below starts from the
published state.

A word on terms used below. The **settled frame** is the last picture captured while the window was shown,
about 200 to 300 ms after the reveal. The **top band** is the top 46 px of the window, where the title bar or
header bar is. A **spot** is a small area where the app moves something by itself (a caret, Chrome's tab
spinner, kitty's cursor); the old test lists these by hand.

## How the truth was set

Every run got a "truth": real flash or not. It came from these checks, in this order:

1. **Every run the verdict flags for the built version (123 runs), by eye, at full resolution.** The flagged
   frames were grouped by where their changes are (21 groups), one member of each group was looked at, and then
   every flagged frame of each run that looked like "not a flash" was looked at too. Result: 114 real, 9 not.
   The first pass looked only at the first flagged frame of each run, and 4 runs were wrongly called "not a
   flash"; see "Corrections".
2. **Runs the verdict flags for main (423 runs).** A seeded sample of 68 (4 per app and load) was looked at:
   68 of 68 real (see-through, black, old smaller size, missing panels). Every other flagged main run is also
   flagged by the OpenCV judge below, or its settled frame is itself 98% or more empty. They count as real.
3. **Passed runs with a change in the top band only (31 frames, all looked at).** 17 are real (the misses
   above), 14 are focus restyles (VS Code buttons grey to white, header icons). Measured split: every real one has
   at least 2% of the band newly empty (see-through, black or desktop blue); every restyle has 0% newly empty and
   at most 4.2% of the band changed (`data/band.csv`).
4. **Passed runs with a change only inside a spot (5,471 frames).** A seeded sample of 40 was looked at: 40 of 40
   are the caret, the tab spinner or kitty's cursor.
5. **Changes under the threshold (6,094 frames, largest change 1 to 24 of 255).** The most any of them changes by
   more than 8 is 0.032% of the window (image viewer, 265 pixels, a header restyle seen by eye). Most change by
   4 or less (`data/faint.csv.gz`). None is a flash.
6. **Frames identical to the settled frame.** They cannot be a flash unless the settled frame itself is wrong.
   Every settled frame was compared with the usual settled frame of the same app and size
   (`data/settled-vs-usual.csv`). Only these differ by 10% or more: runs already flagged, and kitty in the busy
   rounds, where the see-through terminal shows a white load window behind it (pure white pixels whose share
   changes with where the window was placed). So none is a miss.
7. **24 randomly chosen passed runs, whole window, by eye:** 24 of 24 look finished.

How sure: the built version is checked frame by frame, so its truth is firm. main's flagged runs rest on a
sample of 68 plus agreement with the OpenCV judge. Passed runs rest on the measured checks 4 to 6 and the
samples. A flash that only shows on the real screen cannot be in this truth at all.

**What counts as a flash.** As in `docs/FLASH_DETECTION.md`: any picture after the reveal that is not the
finished window, a half-drawn one included. Not a flash: a change the app makes on purpose while it runs (a
caret, a spinner, a status text, a cursor trail) and the restyle of a window that becomes active (grey labels or
dim buttons turning normal). Choice made in this run; see the record for how to undo it.

## The independent OpenCV judge

To check the per-pixel test with something that does not share its rule: both pictures are laid over mid grey
and over desktop blue, turned into CIE Lab colour, and a pixel counts as visibly changed when its colour distance
dE76 is over 10. A frame is visibly changed when one connected group of such pixels has 16 or more pixels.

Against the verdict, run by run: every frame that only the OpenCV judge calls changed below the top band lies
inside a spot (5,471 of 5,471). The verdict flags 18 runs that the OpenCV judge does not: 8 one-picture runs
(nothing to compare) and 10 busy Chrome first-start runs on main whose settled frame is itself empty. The empty
test caught those; the per-pixel test alone would have passed them.

A shape test (normalised cross-correlation of each changed area) tells a restyle from a change of content: the
grey Qt 6 labels score 0.957 and 1.0, missing text or a moved panel score below 0.9 (`data/shape-built.csv`).
A first version with edge maps found only 2 of the 12 restyles (grey text has weak edges) and was dropped.

## Accuracy per app, original rule and revised rule

"Right" means the verdict and the truth agree. Real flashes are runs with at least one real flash.

Both rules, judged on the same 1600 runs (MEASURED, `data/runs.csv`). The revised rule is described below.

| App | Version | Load | Runs | Real flashes | Original: flagged | false alarms | misses | right | Revised: flagged | false alarms | misses | right |
| :-- | :-- | :-- | --: | --: | --: | --: | --: | --: | --: | --: | --: | --: |
| Chrome, first start | main | quiet | 40 | 40 | 40 | 0 | 0 | 40 of 40 | 40 | 0 | 0 | 40 of 40 |
| Chrome, already running | main | quiet | 40 | 30 | 30 | 0 | 0 | 40 of 40 | 30 | 0 | 0 | 40 of 40 |
| VS Code | main | quiet | 40 | 39 | 39 | 0 | 0 | 40 of 40 | 39 | 0 | 0 | 40 of 40 |
| Text editor, after a reset | main | quiet | 40 | 5 | 5 | 0 | 0 | 40 of 40 | 5 | 0 | 0 | 40 of 40 |
| Text editor, one open | main | quiet | 40 | 17 | 17 | 0 | 0 | 40 of 40 | 17 | 0 | 0 | 40 of 40 |
| Image viewer | main | quiet | 40 | 21 | 21 | 0 | 0 | 40 of 40 | 21 | 0 | 0 | 40 of 40 |
| Calculator | main | quiet | 80 | 31 | 31 | 0 | 0 | 80 of 80 | 31 | 0 | 0 | 80 of 80 |
| Qt 5 Assistant | main | quiet | 40 | 25 | 25 | 0 | 0 | 40 of 40 | 25 | 0 | 0 | 40 of 40 |
| Qt 6 Assistant | main | quiet | 40 | 37 | 37 | 0 | 0 | 40 of 40 | 37 | 0 | 0 | 40 of 40 |
| kitty, clear | main | quiet | 40 | 40 | 40 | 0 | 0 | 40 of 40 | 40 | 0 | 0 | 40 of 40 |
| ffplay, black video | main | quiet | 40 | 15 | 0 | 0 | 15 | 25 of 40 | 15 | 0 | 0 | 40 of 40 |
| xterm, black | main | quiet | 40 | 0 | 0 | 0 | 0 | 40 of 40 | 0 | 0 | 0 | 40 of 40 |
| Chrome, first start | built | quiet | 40 | 0 | 0 | 0 | 0 | 40 of 40 | 0 | 0 | 0 | 40 of 40 |
| Chrome, already running | built | quiet | 40 | 1 | 1 | 0 | 0 | 40 of 40 | 1 | 0 | 0 | 40 of 40 |
| VS Code | built | quiet | 40 | 9 | 9 | 0 | 0 | 40 of 40 | 9 | 0 | 0 | 40 of 40 |
| Text editor, after a reset | built | quiet | 40 | 0 | 0 | 0 | 0 | 40 of 40 | 0 | 0 | 0 | 40 of 40 |
| Text editor, one open | built | quiet | 40 | 0 | 0 | 0 | 0 | 40 of 40 | 0 | 0 | 0 | 40 of 40 |
| Image viewer | built | quiet | 40 | 0 | 0 | 0 | 0 | 40 of 40 | 0 | 0 | 0 | 40 of 40 |
| Calculator | built | quiet | 80 | 0 | 1 | 1 | 0 | 79 of 80 | 1 | 1 | 0 | 79 of 80 |
| Qt 5 Assistant | built | quiet | 160 | 50 | 50 | 0 | 0 | 160 of 160 | 50 | 0 | 0 | 160 of 160 |
| Qt 6 Assistant | built | quiet | 160 | 30 | 34 | 4 | 0 | 156 of 160 | 33 | 3 | 0 | 157 of 160 |
| kitty, clear | built | quiet | 40 | 0 | 0 | 0 | 0 | 40 of 40 | 0 | 0 | 0 | 40 of 40 |
| ffplay, black video | built | quiet | 40 | 0 | 0 | 0 | 0 | 40 of 40 | 0 | 0 | 0 | 40 of 40 |
| xterm, black | built | quiet | 40 | 0 | 0 | 0 | 0 | 40 of 40 | 0 | 0 | 0 | 40 of 40 |
| Chrome, first start | main | busy | 20 | 20 | 20 | 0 | 0 | 20 of 20 | 20 | 0 | 0 | 20 of 20 |
| Chrome, already running | main | busy | 20 | 20 | 20 | 0 | 0 | 20 of 20 | 20 | 0 | 0 | 20 of 20 |
| VS Code | main | busy | 20 | 20 | 20 | 0 | 0 | 20 of 20 | 20 | 0 | 0 | 20 of 20 |
| Text editor, one open | main | busy | 20 | 0 | 0 | 0 | 0 | 20 of 20 | 0 | 0 | 0 | 20 of 20 |
| Image viewer | main | busy | 20 | 20 | 20 | 0 | 0 | 20 of 20 | 20 | 0 | 0 | 20 of 20 |
| Qt 5 Assistant | main | busy | 20 | 20 | 20 | 0 | 0 | 20 of 20 | 20 | 0 | 0 | 20 of 20 |
| Qt 6 Assistant | main | busy | 20 | 20 | 20 | 0 | 0 | 20 of 20 | 20 | 0 | 0 | 20 of 20 |
| kitty, clear | main | busy | 20 | 19 | 18 | 0 | 1 | 19 of 20 | 19 | 0 | 0 | 20 of 20 |
| Chrome, first start | built | busy | 20 | 0 | 0 | 0 | 0 | 20 of 20 | 0 | 0 | 0 | 20 of 20 |
| Chrome, already running | built | busy | 20 | 0 | 0 | 0 | 0 | 20 of 20 | 0 | 0 | 0 | 20 of 20 |
| VS Code | built | busy | 20 | 0 | 0 | 0 | 0 | 20 of 20 | 0 | 0 | 0 | 20 of 20 |
| Text editor, one open | built | busy | 20 | 0 | 0 | 0 | 0 | 20 of 20 | 0 | 0 | 0 | 20 of 20 |
| Image viewer | built | busy | 20 | 0 | 0 | 0 | 0 | 20 of 20 | 0 | 0 | 0 | 20 of 20 |
| Qt 5 Assistant | built | busy | 20 | 13 | 13 | 0 | 0 | 20 of 20 | 13 | 0 | 0 | 20 of 20 |
| Qt 6 Assistant | built | busy | 20 | 11 | 15 | 4 | 0 | 16 of 20 | 14 | 3 | 0 | 17 of 20 |
| kitty, clear | built | busy | 20 | 0 | 0 | 0 | 0 | 20 of 20 | 0 | 0 | 0 | 20 of 20 |
| **All** | | | 1600 | 553 | 546 | 9 | 16 | 1575 of 1600 | 560 | 7 | 0 | 1593 of 1600 |

## Planted flashes

188 passed runs (a seeded sample of 8 per app and version, plus up to 8 one-picture runs) were copied with one
made-up flash each, 8,018 copies in all. 5 of the 188 runs turned out to be real flashes themselves (main
ffplay, title bar), so every copy of them is flagged by the revised rule whatever was planted; they are left out
below: 183 runs, 7,770 copies (MEASURED, `data/planted.csv`, column `run_truth`). "One frame" sums three places:
the first frame replaced, one extra frame put after the first, and a middle frame replaced (runs with 3 or more
frames). "Only picture" is a run with one saved picture whose picture was replaced. "White in every frame" is a
window that is white for the whole capture.

| Planted bad frame | One frame: original | One frame: revised | Only picture: original | Only picture: revised | Copies that change fewer than 16 pixels by more than 24 |
| :-- | --: | --: | --: | --: | --: |
| White window | 429 of 429 | 429 of 429 | 0 of 32 | 0 of 32 | 0 of 429 |
| Black window | 393 of 429 | 429 of 429 | 24 of 32 | 24 of 32 | 0 of 429 |
| See-through window | 429 of 429 | 429 of 429 | 24 of 32 | 24 of 32 | 0 of 429 |
| Half see-through | 429 of 429 | 429 of 429 | 24 of 32 | 24 of 32 | 0 of 429 |
| Old layout (70% size) | 393 of 429 | 429 of 429 | 0 of 32 | 0 of 32 | 0 of 429 |
| Content shifted | 393 of 429 | 393 of 429 | 0 of 32 | 0 of 32 | 0 of 429 |
| Lower half white | 357 of 429 | 357 of 429 | 0 of 32 | 0 of 32 | 72 of 429 |
| Grey patch, 5% of the window | 429 of 429 | 429 of 429 | 0 of 32 | 0 of 32 | 0 of 429 |
| Grey patch, 1% | 429 of 429 | 429 of 429 | 0 of 32 | 0 of 32 | 0 of 429 |
| 8x8 change | 429 of 429 | 429 of 429 | 0 of 32 | 0 of 32 | 0 of 429 |
| 4x4 change | 429 of 429 | 429 of 429 | 0 of 32 | 0 of 32 | 0 of 429 |
| 3x3 dot (9 pixels) | 0 of 429 | 0 of 429 | 0 of 32 | 0 of 32 | 429 of 429 |
| Whole window 16 levels off | 0 of 429 | 429 of 429 | 0 of 32 | 0 of 32 | 429 of 429 |
| Quarter of the window 20 levels off | 0 of 429 | 429 of 429 | 0 of 32 | 0 of 32 | 429 of 429 |
| Top 40 px black | 0 of 429 | 429 of 429 | 0 of 32 | 0 of 32 | 0 of 429 |
| Top 40 px white | 0 of 429 | 429 of 429 | 0 of 32 | 0 of 32 | 0 of 429 |
| Change inside a named spot | 0 of 243 | 0 of 243 | - | - | 0 of 243 |
| White in every frame | 0 of 151 | 0 of 151 | - | - | - |

Notes:

- The 3x3 dot changes 9 pixels, under the 16-pixel minimum, on purpose: both rules pass it. Whether a person sees
  a 3x3 dot for one frame is a GUESS (probably not).
- "White half" on Chrome changes nothing visible (Chrome's page is white). These copies are not misses.
- Black, shift and old layout on ffplay and xterm: the original misses them because only the title bar changes.
  The revised rule finds the black and old-layout copies; it misses the 2 px shift on ffplay (36 of 429 shift
  copies), where only the title text moves by 2 px.
- "Top 40 px white" removes the title text and the window buttons (684 to 5,815 pixels change by more than 24).
  The original finds none. The second revision (`v2`) found it only for VS Code and the image viewer (74 of 429),
  because that change stays under the 25% band limit; the band rule for missing content (rule 4 below) finds
  429 of 429.
- "Faint" (the whole window, or a quarter of it, 16 or 20 levels brighter or darker) is under the 24 threshold.
  That a person sees it for one frame is a GUESS; the revised rule counts it, and real data has no such change
  (check 5 above), so it costs no false alarm here.
- A window that is white for the whole capture, or a run whose only picture is wrong but not empty, cannot be
  found by comparing a run with itself. Both rules pass them. The cross-run check (check 6) can find them in a
  test batch, but it raised 22 false alarms for see-through apps under load and found nothing real, so it is not
  part of the rule.

## The revised rule (v3)

Four changes to the per-pixel test; the empty test is unchanged.

1. **The top band is judged.** A frame counts when 2% or more of the band's pixels are empty (see-through,
   black or desktop blue) in the frame and not in the settled frame, or when 25% or more of the band changed by
   more than 24. A restyle of an active window stays under both (most seen: 0% and 4.2%).
2. **A faint change counts.** Below the band and outside the spots, a frame counts when 2% or more of the window
   changed by more than 8 (real frames: at most 0.032%).
3. **Two kinds of small change do not count.** The changed pixels are grouped (groups closer than 12 px
   joined). A group whose changed pixels form a line at most 4 px wide and 8 to 48 px high is a caret. A group
   whose box is under 2% of the window, whose two pictures both have structure, and whose normalised
   cross-correlation is 0.9 or more is a restyle (same shapes, other colours). A frame counts when the groups
   that are neither have 16 or more changed pixels together.
4. **Missing content in the band counts.** Inside the band, the same groups are made; a group that is flat in
   the frame (structure under 8) and drawn in the settled frame (8 or more) is a title or a button not drawn
   yet. 16 or more such pixels make the frame count.

How it got there (each step MEASURED):

- `v2a` also let a small "removed item" pass (structure in the frame, flat in the settled frame), meant for the
  status text Qt clears. A patch on a flat background looks the same: it found 1% patches in 25 of 429
  one-frame copies, 8x8 changes in 37 and 4x4 changes in 58 (the original: 429 each). Dropped.
- `v2` (rules 1 to 3) found the white title bar in only 74 of 429 copies.
- A first try at rule 4 counted every band group that was not a caret or a restyle. It flagged the text
  editor's header restyle in 6 of 24 runs with band changes (those groups keep their shapes but change tone,
  so their correlation is 0.43 to 0.78). Narrowed to missing content: 24 of 24 right.
- `v3` (rules 1 to 4) gives the same verdict as `v2` on all 1600 real runs (0 differences).

Result on the 1600 real runs (the table above, columns "revised"): 1593 of 1600 right. It differs from the
original on 18 runs only: the 16 misses are now found (all by the top-band rule) and 2 Qt 6 false alarms (pure
restyles) are gone. It flags no run that the original passed other than those 16. Left: 7 false alarms (Qt 6 6,
where the app also clears a status text; calculator 1, a caret next to a button that changes). Misses: 0 against
this truth set.

**Caution.** The top-band numbers (2% and 25%) were chosen from these same pictures, and the truth of the
passed runs was found with the help of the same band measure. So "0 misses" is measured on the data the rule was
tuned on. A new batch, judged by eye before the rule is run, is needed to confirm it.

## What the test still cannot see

- Anything on the real screen: the panel, scan-out, tearing, what a camera or a person sees. The phone check is
  its own run (`flash-truth-rig`).
- A window that is still wrong, but not empty, when the capture ends, and a one-picture run whose picture is
  wrong but not empty (white page, half drawn). Here none was found (check 6), but the test would not see one.
- A change inside a spot, and a change of 15 pixels or fewer.
- A title bar whose text is drawn a few pixels off (ffplay copies shifted by 2 px: 36 of 429 missed). The band
  rules see only newly empty, mostly changed or missing content there; a title bar moved inside the band is
  none of these.
- A status text or other small item that the app shows and then clears looks like a flash (6 Qt 6 runs).
- A restyle that is larger than 2% of the window, or a small real change that keeps the same shapes (for example
  an icon drawn in the wrong colour for a frame), is judged by the restyle rule; the planted test found no such
  miss, but it did not plant one.

## Corrections

- 2026-12-26, to `docs/FLASH_DETECTION.md` and record 6.55: "main ffplay, either test: 0 of 40" is wrong; 15 of
  40 runs showed the title bar undrawn or at the old width. The test skipped the top band and does not run the
  empty test for black apps.
- 2026-12-26, to `docs/FLASH_DETECTION.md`: the built version's "VS Code 9 of 40: title buttons and corners change
  with focus" and "Chrome running 1 of 40: toolbar icons change with focus" are not focus changes: the buttons and
  icons are missing in the first frames and appear later. The counts stay; they are small real flashes.
- 2026-12-26, to my own first labels in this run: 4 busy Qt 6 runs (753 r7, 754 r5, r6, r7) were first called
  "not a flash" from their first flagged frame; a later frame shows the Open Pages panel drawn about 5 px off.
  They are real flashes (`data/eye-correction.csv`).
- 2026-12-26, to my own first look at a random sample: busy built kitty round 753 run 3 was first called a miss;
  its white part is a load window seen through the see-through terminal.

## Not run

- No new capture, no private Shell, no live session, no real screen, no camera: this run only judged existing
  pictures. The phone check is `flash-truth-rig`.
- The product's copy of the rule (`assets/gnome/modern/flash_compare.js`, draft PR #113, branch
  `feat/flash-diagnostics`) was read, not changed: it has the same top-band skip and the same 24 / 16 rule, so it
  has the same misses. Porting `v3` there is a next step.
- Other GNOME versions, Xorg, the main laptop, other apps.
- Not every flagged main run was looked at by eye (68 of 423).

## Not sure

- Whether a person sees a 3x3 dot, or a faint change of 16 levels, for one frame (GUESS: the dot no, the faint
  change maybe). The phone check can answer it.
- Whether the Qt 6 grey labels are only the inactive palette (READ from how they look; the probe logs no focus
  events).
- Whether the VS Code and Chrome buttons are missing because Chromium draws its window buttons late or because
  of the reveal (not measured).
