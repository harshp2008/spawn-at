# QT-WAYLAND-SIZE-01: findings

Run on 2026-12-20, 12:10 to 16:36 IST, with a stop from 13:23 to 16:19. Model: Claude Opus 5.5.
README.md says what the batches are.

Labels: MEASURED means it was run here. READ means it comes from source code. GUESS means not tested.

## The answer

The cause was found and a small fix works. Before it, a Qt window on Wayland that had to grow from
700x500 to 1100x760 ended at the wrong size in 32 of 90 runs. With it, in 0 of 90 (MEASURED,
`data/counts.csv`).

For a user: `spawn-at spawn --size 1100 760 --anchor bottom-right` now gives a Qt app that size, in the
right place, also when the app remembers a smaller window.

## What goes wrong

Two things have to meet.

1. **Qt sends one update too early.** When Qt gets a new size, it tells the compositor the new window size
   and then draws. Sometimes it also sends its new minimum size in between, and with that it commits,
   which means "apply what I sent so far". The old, smaller picture is still attached at that moment.
   READ: `QWaylandXdgSurface::propagateSizeHints` in Qt 5.15 and 6.4.2 ends with a commit.
2. **Mutter cuts the new size to the old picture and keeps it.** A window may not be larger than its
   picture, so Mutter cuts 1100x760 to 700x500. The big picture comes a few ms later, without a new
   window size, and Mutter does not work it out again. READ: Mutter 46.2,
   `meta_wayland_shell_surface_determine_geometry`.

The result is a 1100x760 picture in a window that GNOME thinks is 700x500. spawn-at then waited its full
250 ms and placed the window for 700x500.

MEASURED, from the Wayland messages of 40 app starts (`data/wayland-messages.csv`):

| | Early commit seen | Not seen |
| :-- | --: | --: |
| Before the fix: window stuck | 4 | 0 |
| Before the fix: window right | 0 | 12 |
| First version of the fix: window got stuck, the retry fired | 11 | 0 |
| First version of the fix: window never stuck | 0 | 13 |

So the early commit was there in 15 of 15 stuck starts and in 0 of 25 good ones.

## The hypotheses

| | Hypothesis | What it predicts | Result |
| :-- | :-- | :-- | :-- |
| H1 | Qt puts its saved size back after our request | Qt sends 700x500 again later | Ruled out. Qt drew 1100x760 and never sent 700x500 again |
| H2 | Our request comes too early and is lost | Qt does not answer it | Ruled out. Qt got and answered it in the stuck starts too |
| H3 | Our wait ends too soon, on Qt's first picture | The wait is short in bad runs | Ruled out. In the 36 wrong runs that grew on both axes (before the fix) it lasted the full 250 ms |
| H4 | An early commit with the old picture attached, and Mutter's cut | The early commit is there in bad runs only | Confirmed, 15 of 15 against 0 of 25 |

H4 also explains why only growing fails: a picture that is already large enough is never cut.

## The fix

After a size request, the extension looks every 10 ms, for at most 1500 ms, for exactly this state: the
picture has the requested size and the window does not. Then it asks for a height 1 px smaller, and for
the real height once the window has followed. Qt has to draw for that, so it sends its size again. The
window is still hidden in the normal case.

It is only for native Wayland windows with a size request. X11 windows, the texture gate and
`wait.strategy = legacy` are unchanged. The code is the same in both copies of the extension.

**The first version did not work well enough.** It asked for the same size a second time. It fired on 16
windows in 90 runs and repaired 13, so 3 stayed wrong (MEASURED, `F-*`). The recordings show why: Qt does
not commit the same picture twice, so its answer often never takes effect. In 4 of 4 failed retries Qt
sent no commit after its last size, in 7 of 7 that worked it sent one (MEASURED, `E-*`; READ:
`QWaylandWindow::commit`, "Buffer already committed, ignoring").

## Before and after

Wrong final size. A window with the wrong size was also in the wrong place, in every case.

| Case | Before | After | Windows repaired |
| :-- | --: | --: | --: |
| Qt 5, 700x500 to 1100x760 | 18 of 45 | 0 of 45 | 13 |
| Qt 6, 700x500 to 1100x760 | 14 of 45 | 0 of 45 | 11 |
| Qt 5, 700x900 to 1100x760 | 3 of 15 | 0 of 15 | 0 |
| Qt 6, 700x900 to 1100x760 | 2 of 15 | 0 of 15 | 2 |
| Qt 5, saved at 1100x760 | 0 of 10 | 0 of 10 | 0 |
| Qt 6, saved at 1100x760 | 0 of 10 | 0 of 10 | 0 |
| Qt 5, saved at 1400x900 | 0 of 10 | 0 of 10 | 0 |
| Qt 6, saved at 1400x900 | 0 of 10 | 0 of 10 | 0 |
| `gnome-text-editor` (GTK 4) | 0 of 16 | 0 of 16 | 0 |
| `eog` (GTK 3) | 0 of 16 | 0 of 16 | 0 |
| Chrome | 0 of 10 | 0 of 10 | 0 |

- The bug still happened in the "after" runs: 26 windows got stuck and 26 were repaired.
- A repaired window was shown a median of 30 ms after the size request, at most 60 ms. A stuck window that
  grew on both axes used to take 250 ms and was then wrong.
- Frames of a wrong size that were painted: 0 runs, before and after.

**Is Chrome slower?** No. The first 10 runs with the fix took a median of 55 ms, against 25 ms before, but
they were made 3.5 hours later. So old and new were run back to back (old, new, new, old): 29.2 ms with
the old code and 28.3 ms with the new, 20 runs each, all 40 right. One run with the new code took 203 ms.
Single slow runs also happened with the old code (`eog` 233 ms).

## The stop at 13:23

The guard found this line in the journal of the real GNOME Shell, logged at 13:20:56 during the `eog`
batch, and stopped the suite before Chrome:

`meta_window_set_stack_position_no_sync: assertion 'window->stack_position >= 0' failed`

The owner decided that it is not related to this run. The evidence (MEASURED, `data/live-session.txt`):

- The same line came 10 more times while the private Shell was off: at 13:36:00, 14:02:50, 14:22:27
  (3 times), 15:43:38 (3 times), 15:49:06 and 16:17:10.
- It is in the journal on 33 of the 34 days from 2026-11-17 to 2026-12-20. Only 2026-12-19 has none.

After that the guard let exactly this line pass and still stopped on any other. One more kind of line,
`meta_wayland_buffer_process_damage: assertion 'buffer->resource' failed`, came at 15:43:40. The private
Shell was off then, and the line is also in the journal on 8 earlier days since 2026-11-19. It was not
added to the guard's exception.

The real Shell kept its process number 6613 and its start time through the whole run. No line named
spawn-at or the extension.

## Choices that can be undone

- The height is changed and not the width. An app whose minimum height is the requested height may refuse
  1 px less. Then nothing is gained, and the real height is asked for again after 1500 ms (node test).
- At most two repairs. A second one uses 2 px. It was never needed in the runs.
- No new setting. `wait.strategy = legacy` turns the repair off in the modern copy. The copy for GNOME 42
  to 44 has no such setting.

## Corrections

- **2026-12-20.** The task text gave other numbers for the run before this one. The right baseline from
  `native-wayland-choice-01` is 3 bad of 5 growing runs: Qt 5 1 of 2 and Qt 6 2 of 3. The pages of that run
  have it right.
- **2026-12-20.** That run called the cause "not known". It is known now.
- **2026-12-20.** An interim report of this run said that the first version repaired none of the windows
  it fired on. That was wrong, because one log was not complete yet. It repaired 13 of 16.

## Bugs found

1. The Qt size bug, fixed here.
2. The test suite script printed "done" although the guard had refused the Chrome batch. The Chrome runs
   were made later. Only a throwaway script was affected.

## Not run

- GNOME 42 to 45 and 47 to 50. The copy for 42 to 44 has only node tests.
- Fractional scaling and more than one monitor.
- The real GNOME session of the owner. The fix is not installed.
- Qt apps other than Qt Assistant, and other Qt versions.

## Not sure

- Other work was running on the computer, and the load was not the same in all batches (`mean_load` in
  `counts.csv`). Load changes how often the bug happens. That is why the number of repaired windows is
  given, not only the wrong ones.
- In the Qt 5 batch from 700x900 the bug did not happen at all with the fix, so those 15 runs do not show
  a repair. The Qt 6 batch does, twice.
- GUESS: newer Qt or Mutter versions may have changed one of the two halves. Their code was not read.
