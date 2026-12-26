# zero-flash-01: findings

OLD-LAPTOP (ASUS VivoBook X521FL, i7-10510U 4 cores and 8 threads, 7 GiB, Ubuntu 26.04.1, kernel 7.0.0-56, GNOME
Shell 50.1, Xwayland 24.1.10), 2026-12-26, 07:49 to about 17:00 IST. All captures are in-compositor: a private
headless GNOME Shell 50.1 at 1920x1080 saved every frame it showed. This is not the real screen and not a live session.
"Flagged" means the per-pixel test of record 6.57 (`orig` and `v3`, which agreed in every cell) found a shown frame
that differs from the settled one.

## What the person using spawn-at gets

With `wait.x11_marker` on, and an idle laptop, no XWayland window showed a picture laid out for another size in 480
runs over 12 apps (`ba1bcc7`). Before this run it happened to Qt 5 in 5 of 40 runs, Qt 6 in 17 of 40 and VS Code in 3
of 40. Qt windows now appear about 45 to 49 ms later than before; most others 0 to 10 ms later. Chrome's first start
is not slower than without the marker in what you see: its content arrives at the same moment.

## 1. Why the marker let old layouts through (MEASURED, traced test builds)

- In 26 of 30 traced runs the window was empty when the marker went in. The program's first drawing after the
  resize was still for the old layout. So marking only empty spots (fault G as first described) was only part of it.
- Qt draws its whole window 4 to 8 times in the first 40 ms after a resize (idle), and up to 100 ms and more on a
  busy laptop. The dock panels can move in a later drawing. Qt sets no opaque region, and its window is not 32-bit.
- VS Code and Chrome keep their opaque region at the old size until 49 to 90 ms after the order. A drawing after the
  switch can still be the old frame cut down. That frame has opaque content at the new rounded corners that the
  region leaves out.
- Chrome's first start declares no opaque region and redraws its whole window every 2 to 20 ms while it starts.
- GTK 4.22 declares one plain rectangle as its opaque region.
- Mutter 50.1 never sends `_NET_WM_SYNC_REQUEST` for this resize: the sync counter stayed 0 in 50 of 50 traced runs
  (VS Code, Qt 6, Chrome). Dead end.

## 2. The six steps

| Step | Commit | What it does | Kept |
| :-- | :-- | :-- | :-- |
| 1 | `24b9c75` | Mark spots that hold a drawing too; only a drawing after the marker counts | yes |
| 2 | `61b2f94` | When the program sends exactly its old picture again, mark again and wait up to 150 ms | yes |
| 3 | `732e3f2` | Wait for quiet only in windows that held a drawing | replaced by 4 |
| 4 | `effc464` | Shape rule for windows with a rounded-corner region (at most 300 ms); quiet rule for the rest | yes |
| 5 | `80bec81` | The quiet counts from when the helper saw the cover | yes |
| 6 | `ba1bcc7` | No shape wait for a 32-bit window without a shape; quiet only for windows that are not 32-bit, 40 ms | yes |

## 3. Idle counts, 40 runs per app (MEASURED, `data/matrix.csv`, `data/matrix-step6.csv`)

Base `d167a03` and step 5 `80bec81` took turns in rounds 961 to 964. Step 6 `ba1bcc7` ran alone in rounds 981 to 984,
the same afternoon. Load at the start of each arm 0.73 to 1.94.

| App | base | step 5 | step 6 |
| :-- | --: | --: | --: |
| Qt 5 (Qt Assistant) | 16 of 40 | 3 of 40 | 1 of 40 |
| Qt 6 (Qt Assistant) | 17 of 40 | 3 of 40 | 0 of 40 |
| VS Code | 3 of 40 | 0 of 40 | 0 of 40 |
| Chrome, first start | 0 of 40 | 0 of 40 | 0 of 40 |
| Chrome, running | 0 of 40 | 0 of 40 | 0 of 40 |
| text editor (reset, running), calculator, eog, ffplay black, kitty clear, xterm black | 0 of 40 each | 0 of 40 each | 0 of 40 each |
| all 12 apps | 36 of 480 | 6 of 480 | 1 of 480 |

What the flagged Qt frames were (`data/qt-flag-kinds.txt`, a pixel-place rule checked by eye on 7 runs):

| Kind | base | step 5 | step 6 |
| :-- | --: | --: | --: |
| Qt 5 laid out for another size | 5 | 0 | 0 |
| Qt 5 contents-tree row moved (the app's own tree loading) | 11 | 3 | 1 |
| Qt 6 laid out for another size (dock split 2 to 4 px off) | 17 | 3 | 0 |

Calculator, 40 more runs per arm (base and step 6 taking turns, `data/calc-extra.csv`): base 1 of 40, step 6 2 of 40;
all three are the caret, focus ring and clear icon of the entry field (by eye). Calculator over 80 runs: base 1, step 6 2.

Native Wayland (the marker is not used; `data/native.csv`): editor 0 of 10, eog 0 of 10, calculator 1 of 10. The
calculator one is a size flash: its first frame was its own 360x616 before the native wait resized it, on its first
start. Native total 1 of 30.

## 4. Cost (MEASURED, `data/waits.txt`, `data/waits-step6.txt`)

Median time from the resize order to the show (`marker_waited_ms`), 40 runs per arm:

| App | base | step 5 | step 6 |
| :-- | --: | --: | --: |
| Qt 5 | 47.0 | 80.4 | 96.3 |
| Qt 6 | 49.2 | 82.2 | 94.3 |
| VS Code | 101.7 | 108.7 | 111.2 |
| Chrome, first start | 209.0 | 312.4 | 215.2 |
| Chrome, running | 53.3 | 52.6 | 61.0 |
| editor, reset | 99.1 | 123.8 | 105.4 |
| editor, running | 43.5 | 65.4 | 43.2 |
| calculator | 121.7 | 165.2 | 124.8 |
| eog | 103.8 | 115.2 | 122.4 |
| ffplay black | 119.8 | 119.7 | 121.2 |
| kitty clear | 155.4 | 156.5 | 159.7 |
| xterm black | 126.2 | 132.0 | 130.6 |

In the step 6 rounds the `gortex` code-index job used about one core. The 90th percentiles of Chrome running (72 to
151 ms) and VS Code (116 to 162 ms) grew. In those runs the program drew late itself and the helper added 3 to 16 ms.
GUESS: the conditions, not the helper. One Chrome-running run waited 218 ms after Chrome's drawing with no flash (bug 6).

Chrome's first start (MEASURED from the 6.55 cells, `data/chrome-first-start.txt`): the first frame with content came
at a median of 189 to 241 ms without the marker and 213 to 230 ms with it. Without the marker an empty window was
shown at about 49 ms first. The marker's own time after Chrome's drawing: 4.7 to 6.3 ms on average when idle, 8.3 and
9.7 ms busy. So there is nothing for spawn-at to cut short of showing the empty window again.

## 5. Busy laptop (MEASURED, `data/matrix-busy.csv`, `data/waits-busy.txt`)

The fixed load of 6.55 (`busy-on.sh`: Chrome with 3 animated tabs, an editable 2000-line text window, nautilus,
ffplay playing video, all inside the private Shell; on the host 4 busy loops and 1 GiB held and touched), base and
step 6 taking turns, rounds 991 and 992, 20 runs per app per arm, load 6 to 9 while it ran.

| App | base | step 6 |
| :-- | --: | --: |
| Qt 5 | 14 of 20 (10 layout, 4 tree row) | 1 of 20 (tree row) |
| Qt 6 | 16 of 20 (layout) | 0 of 20 |
| VS Code | 2 of 20 | 0 of 20 |
| Chrome, running | 1 of 20 (empty frame, bug 5) | 0 of 20 |
| Chrome first start, editor running, eog, kitty | 0 of 20 each | 0 of 20 each |
| all 8 apps | 33 of 160 | 1 of 160 |

Median wait, base to step 6: Qt 5 72.1 to 146.1 ms, Qt 6 84.8 to 166.2 ms, eog 102.5 to 129.1 ms; VS Code, Chrome,
editor and kitty within -33 to +7 ms.

Earlier, under a heavier uncontrolled load (another job at 7 cores, private Shell at nice 19), steps 4 and 5 still let
Qt relayouts through (Qt 6 2 to 3 of 10) and 2 of 30 runs showed an empty frame from bug 5. Those counts are in the
record and are not comparable with these.

## 6. Leak check

MEASURED (`data/leak.txt`): a test build of `ba1bcc7` with a visible marker (`--features visible-marker`), round
995, 12 apps, 10 runs each. For every run the marker's seed came from the helper's stderr, and every shown frame was
searched for its 45 patches (a patch counts when 4 of its 16 pixels sit at the right place with the exact value). Found
in 0 of 120 runs (1,880 frames). A planted copy of three patches into each run's first frame was found in 120 of 120,
so the search works. The per-pixel test flagged 0 of these 120 runs.

## Corrections

- My own 08:27 note in the record said Qt 6 made its window 1100x723. That is its client area inside the 1100x760
  frame, not a size Qt chose. Corrected in the record (08:35 entry).
- My 12:20 guess that Chrome's corners made its first start slow was wrong: Chrome declares no region then (12:43).
- The site's X11 page said Qt 5 showed its old layout in 2 of 38 runs. Later counts are higher (6.55: 50 of 160;
  this base: 5 of 40 laid out for another size plus 11 of 40 tree rows). The page now gives all of them.

## Not run

A live GNOME session; the real screen; other GNOME versions; X11 sessions; real users' Qt apps other than Qt Assistant;
Electron apps other than VS Code; macOS and Windows. The step 6 matrix was not interleaved with the base.

## Not sure

- Whether 40 ms of quiet holds for Qt on a busy laptop (see section 5).
- Bug 5 (late answer, empty frame) under a realistic load: seen only with the private Shell at nice 19 next to a
  7-core background job.
- Bug 6 (the shape rule holding a fine Chrome window): seen once, not traced.
