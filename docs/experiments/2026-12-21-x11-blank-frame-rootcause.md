# X11 blank frame: root cause and a 60 ms wait (2026-12-21)

About 00:58 to 03:50 IST. Model Claude Opus 5.5. Nothing was merged, tagged or installed. All runs
used a private headless GNOME Shell 46.0; the live session was checked after every batch and was
not touched.

This repo keeps measured runs in `docs/evidence/`. This page is here because the owner asked for
it, and it points at `docs/evidence/x11-blank-frame-02/`.

## What was found

- The blank frame is XWayland's new, empty window picture, which Mutter shows before the app has
  drawn into it. The texture gate lets it through because it only compares sizes.
- A fixed 60 ms wait after the gate took blank runs from 97 to 27 of 240. It does not help Chrome's
  first start (24 to 21 of 40), which draws its first picture about 300 ms after the resize.
- Waiting for the app's answer to an X11 sync request took blank runs to 8 of 240, but failed the
  success rule (41 runs hit its 250 ms limit, up to +196.5 ms median).

## What shipped

`wait.x11_settle_ms`, default 0 (off), in commit `9cb5740`. Revert that commit to undo it. Off by
default because, with the wait, the calculator ended at the wrong size in 10 of 40 runs against 6 of
40 on main, and the rule set before the run said no more wrong sizes. A later check of 80 more runs
each found 18 with the wait against 21 without, so the owner may decide to turn it on.
Correction (2026-12-21): this first said 22 without, a hand-count error; recounted from the raw
run files (`docs/evidence/x11-blank-frame-02/data/calc-check.txt`).

## Counts

All in `docs/evidence/x11-blank-frame-02/findings.md`, sections 5 and 6, and `TEST_LOG.md` 6.50.

## Not run

Real GNOME on Xorg (old laptop, later), a real screen, other GNOME versions, the GNOME 42 to 44
extension, other apps.
