# X11-BLANK-FRAME-01: findings

Labels: MEASURED means it was run here. READ means it comes from source code or an earlier record, which
is named. GUESS means not tested.

A blank frame is the first picture or pictures of a new window that have the right size but no content
yet. "Read-back" means copying pixels from the window's picture in graphics memory so that the
extension can look at them.

## Answer

No fix ships. Reading a few pixels before showing the window removed 102 of the 110 runs with a blank
frame, but it failed all five parts of the success rule below. It added more than 20 ms in every case,
and in 2 runs it froze the private Shell for more than half a second (0.56 and 0.96 s).

What it means for someone using spawn-at: on X11 and XWayland, a new window can still show one empty
frame for a few tens of milliseconds. Chrome's first start can show it for longer.

## The success rule, written before the first measured run

Written on 2026-12-20 at about 16:46 IST, before the baseline had results. All of these must hold:

1. At most 2 of 40 runs with a blank frame in every cell: editor (saved size deleted, and warm),
   calculator, Qt 5, Chrome cold and Chrome warm.
2. No new frames of an old size.
3. No more wrong final sizes than before (the calculator at 900x700).
4. The median added delay is under 20 ms. Added delay is the time from the size request to the reveal,
   compared with the baseline of the same cell.
5. No new runs that reach the 250 ms cap.

If one of them fails in one cell, there is no fix pull request.

## What was run

MEASURED. A private headless GNOME Shell 46.0 with its own bus and Xwayland. Every app was forced onto
X11; every gate line says XWayland. 6 cells of 40 runs for each build, 480 runs in all.

- main: the extension at `9aa9458`. The command line tool was built at `45ad853`, whose tool source is
  the same as `main`.
- candidate: main plus `data/candidate-raw_gate.js.txt` and `data/candidate-extension.diff`.

The candidate waits for the texture gate as before. It then reads a 4 px column in the middle of the
window (15 % to 95 % of the height) after each repaint. It shows the window when one pixel is not
black, or when the gate's 250 ms are used up.

Cells: editor at 1100x760 and 1100x761 with the saved size deleted before every run ("reset"); the same
with one editor window already open ("warm"); calculator 900x700 and 900x701; Qt Assistant 700x500 and
1000x700; Chrome cold and warm at 700x480 and 1200x800. Each size gets 20 runs.

## What a blank frame is (main build)

MEASURED, `data/blankframes.txt` and `data/compare.txt`.

| App | Runs with a blank frame | What the frame looks like | Blank time, median and longest |
| :-- | --: | :-- | :-- |
| Editor, reset | 19 of 40 | see-through | 44 ms, 68 ms |
| Editor, warm | 4 of 40 | solid black | 68 ms, 85 ms |
| Calculator | 15 of 40 | see-through | 35 ms, 54 ms |
| Qt 5 | 24 of 40 | solid black | 24 ms, 61 ms |
| Chrome, cold | 29 of 40 | see-through or half see-through | 130 ms, 300 ms or more |
| Chrome, warm | 19 of 40 | half see-through, mostly black | 27 ms, 54 ms |

Correction (2026-12-21): two things in this table are wrong. (1) The editor-reset and calculator
frames are not see-through: they show the app's old picture at its old size in a corner, and the rest
is see-through. (2) The Chrome rows are not reliable. In these runs a "Choose password for new
keyring" dialog was open on the private screen and dimmed it. Chrome was measured again with the
dialog prevented in `x11-blank-frame-02`: 24 of 40 blank first starts and 30 of 40 already running,
fully see-through. That run also found Qt 5 blank in 13 of 40 and the warm editor in 8 of 40 on main,
against 24 and 4 here (same rig and sizes, a different session).

- It is usually 1 frame per run. In cold Chrome the median is 5 frames. MEASURED.
- In 3 of 40 cold Chrome runs no good frame came within 300 ms. MEASURED.
- Every blank run had at least 1 repaint at the final size before the window was shown. It then had
  more repaints (median 1 to 3) before the first good frame. The good frame follows the last of them
  within about 1 ms. MEASURED. So "a repaint happened" does not mean "the app has drawn".
- In 8 cold Chrome runs no repaint at all came between the reveal and the first good frame. MEASURED.
- The half see-through Chrome frames may be GNOME's own fade-in. GUESS. Correction (2026-12-21): they
  were taken while a keyring dialog dimmed the screen (see above); this guess is withdrawn.

## Ideas, and what happened to each

The order was: replay the simple rules on the baseline data, then build the pixel check.

| Idea | How it was tried | Result |
| :-- | :-- | :-- |
| Read pixels of the raw window texture (chosen) | live, 40 runs a cell | 110 blank runs became 8; fails the rule |
| Wait for the 2nd or 3rd repaint | replayed on baseline data | 3rd repaint still leaves 13, 2, 10, 7, 22 and 16 blank runs of 40 |
| Wait until repaints stop for 10, 20 or 40 ms | replayed on baseline data | best (40 ms) still leaves 12, 4, 5, 5, 29 and 7 |
| Wait a fixed time | replayed on baseline data | 60 ms leaves 1, 2, 0, 1, 29 and 0; over the 20 ms limit |
| `WindowActor.get_image` | 21 smoke checks, live | never saw content; unsafe (below) |
| `ShapedTexture.get_image` | read only | returns nothing for windows with a frame or a shape |
| Sync counter or frame-drawn message | read earlier records | no usable signal; not tested again |

The six numbers are in this order: editor reset, editor warm, calculator, Qt 5, Chrome cold, Chrome
warm. The replayed rows are MEASURED data with a simulated rule (`data/simple-rules-simulated.txt`).
They assume that an app draws at the same moments whether its window is shown or not. That was not
tested. GUESS.

About the two `get_image` calls:

- `WindowActor.get_image` paints the window as it is on screen. A hidden window has opacity 0, so there
  is nothing to see. READ (`meta-shaped-texture.c` line 943, Mutter 46.2); that this is why all 21
  checks ran out of time is a GUESS. `data/get-image-smoke.txt`.
- It can return nothing, and then GNOME's JavaScript engine stops the whole Shell. This crashed the
  owner's Shell in an earlier experiment. READ (`docs/TEST_LOG.md` 6.29). The throwaway code checked for
  every such case first, and the private Shell did not crash in these runs. MEASURED.
- The sync counter does not move for a resize made by a program on Mutter 46, and the newer counter
  cannot be read from the extension. READ (`docs/TEST_LOG.md` 6.33 and 6.34, `x11-flash-05`).
  Correction (2026-12-21): Mutter sends no sync request for our resize, but a request that we send
  just before the resize is answered (10 of 10 traced runs in each of six cells, `x11-blank-frame-02`).
  So "no usable signal" in the table above is too strong; it is usable, but only from outside the
  Shell, and waiting for it failed that run's success rule.

## Before and after

MEASURED, `data/compare.txt` and `data/runs-compare.csv`. "Added" is the time the pixel check took by
itself. "Total" is the whole wait in the extension, gate plus check, main to candidate (median).

| App | Blank runs, main to candidate | Added, median / longest | Total wait, median |
| :-- | :-- | :-- | :-- |
| Editor, reset | 19 to 1 of 40 | 41 / 96 ms | 81 to 125 ms |
| Editor, warm | 4 to 0 of 40 | 36 / 962 ms | 10 to 53 ms |
| Calculator | 15 to 0 of 40 | 28 / 72 ms | 85 to 118 ms |
| Qt 5 | 24 to 0 of 40 | 21 / 65 ms | 4 to 26 ms |
| Chrome, cold | 29 to 7 of 40 | 202 / 282 ms | 14 to 221 ms |
| Chrome, warm | 19 to 0 of 40 | 25 / 135 ms | 15 to 38 ms |

- The check ran in 237 of 240 runs. It said "content seen" 224 times, and 1 of those 224 still showed a
  blank frame. It ran out of time 13 times. MEASURED.
- The other 3 runs reached the gate's own 250 ms cap, so the check did not start. MEASURED.
- All 7 remaining cold Chrome blank runs are runs where the check ran out of time. MEASURED.

### The rule

| Part | Result |
| :-- | :-- |
| 1. at most 2 of 40 everywhere | not met: cold Chrome 7 of 40 |
| 2. no new old-size frames | not met: calculator 0 to 2 of 40 |
| 3. no more wrong final sizes | not met: calculator 4 to 7 of 40 |
| 4. median added delay under 20 ms | not met in any cell (lowest 21 ms) |
| 5. no new cap hits | not met: 3 gate caps and 13 check timeouts, main had none |

About parts 2 and 3: the calculator sometimes shrinks itself to 360 px wide. That was known before
(`docs/KNOWLEDGE.md`, the texture gate entries). With 40 runs, 4 against 7 cannot be told apart from
chance. GUESS. It is counted as not met because the rule was written that way.

Cold Chrome cannot pass part 4 with any kind of waiting. On main, its first good frame comes a median
of 115 ms after today's reveal. A rule that hides the blank frames must wait at least until then.
MEASURED data.

### The freeze

Reading the pixels stops the Shell until the graphics work is done. READ (`shell-screenshot.c`, GNOME
Shell 46.0, `composite_to_stream`). MEASURED per run, the longest single read:

- median 24 ms;
- over 16.7 ms (one screen frame at 60 Hz) in 167 of 237 runs;
- over 100 ms in 12 runs;
- over 500 ms in 2 runs, both warm editor: 561 and 959 ms.

While the Shell is stopped, the whole desktop is stopped. How long this takes on a real screen and
graphics card was not measured.

## Things that went wrong

- The first pixel check called a function that this version of the engine does not have, so every check
  ended in an error. Fixed in the throwaway code. MEASURED.
- One smoke run used the old code because writing the new file failed. It was noticed by the log lines
  and run again with a check of the file's sha256. MEASURED.
- The first copy of the rig also copied old result folders from the Qt task. Only the six cells named
  above are used.
- The run was interrupted after the last batch (18:03 on 2026-12-20) and written up after 00:13 on
  2026-12-21. The 3 hour limit had passed, so nothing more was run.

## The live session

MEASURED, `data/live-journal.txt`.

- The live Shell is pid 6613, started 2026-12-18, the same at every check.
- Every batch passed the isolation check, the last at 18:03 on 2026-12-20.
- At 00:13 on 2026-12-21 the check failed. The live journal had 4 new lines, at 23:21 and 23:22:
  `[spawn-at] Window is oversized (1920x1080)`. The extension installed on the live session writes this
  when it places a screen-sized window.
- The private Shell's last batch ended at 18:03 and its log was last written at 18:03:40. So these lines
  did not come from this run. GUESS: something on the live session used spawn-at then. It was not
  established what.
- The same line is in the journal on 2026-11-30, 12-04 and 12-18.
- The stop rule covers any new line that names spawn-at. No more runs were made, and the private Shell
  was stopped. The branch was not pushed until the owner answered.
- Added 2026-12-21: the owner says these 4 lines came neither from this run nor from the owner's
  orchestrating session, which launched no windows then. They are treated as unrelated and were not
  looked into further. This replaces "it was not established" as the decision; what did write them is
  still not known.
- 12 lines of the known `meta_window_set_stack_position_no_sync` assertion also appeared. The owner had
  accepted that line.

## Not run

- Real GNOME-on-Xorg. The private Shell is headless Wayland with Xwayland.
- A real screen, with vertical sync, and the live session.
- Other GNOME versions, and the extension copy for GNOME 42 to 44.
- Apps other than the editor, calculator, Qt Assistant and Chrome.
- The fixed-time idea, live.
- Runs of main and candidate taking turns. The two sets ran about 45 minutes apart. The warm editor
  cell had a median load of 3.0 on main and 4.0 on the candidate; the others differ by under 0.8.

## Not sure

- Whether the calculator's 4 against 7 wrong sizes means anything.
- Whether reading pixels would stall as long on the owner's graphics card.
- Why cold Chrome draws late.
- What placed the screen-sized window on the live session at 23:21.

## Choices made without asking

All of them are in throwaway code, so there is nothing to undo in the product.

- The column is 4 px wide, from 15 % to 95 % of the height, so a title bar alone does not count.
- "Black" means every colour channel is 8 or less.
- The check shares the gate's 250 ms instead of adding its own limit.
- "Editor reset" deletes the saved window size before every run, so that each run has to resize.

## What the owner can decide

1. Keep things as they are (recommended). A new Qt window on XWayland can show black for about 24 ms.
2. Try a fixed extra wait of 60 ms for X11 windows, off unless switched on. The replay says it would
   leave at most 2 blank runs of 40 in five cells and change nothing for cold Chrome. Every X11 window
   would appear 60 ms later. It needs a live test before anyone relies on it.
3. Look for a way to read the pixels that does not stop the Shell. None is known today.
