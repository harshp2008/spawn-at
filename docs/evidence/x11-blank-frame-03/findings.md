# X11 blank frame 03: a helper outside the Shell that waits for real content

Run 2026-12-21 12:56 to about 17:00 IST, model Claude Opus 5.5. Private headless GNOME Shell 46.0
with Xwayland 23.2.6 (same packages as `x11-blank-frame-02`). Branch `docs/x11-xwatch-helper`, on top
of `fix/x11-blank-frame-wait` (PR #106, not merged). The live session was never touched: the live
Shell stayed pid 6613 and the isolation check passed before and after every cell.

## In short

- A small helper program outside GNOME Shell watched the private X display. It read a few pixels of
  XWayland's own picture of each window, and told a test copy of the extension when the app had
  really drawn. The extension kept the window hidden until then, with a 250 ms limit.
- It works for warm starts. Over 400 runs in nine app setups, a stricter pixel test (below) found a
  bad first frame in 231 runs on main and 15 runs with the helper.
- It did **not** pass the rule set before the run, so nothing was built into spawn-at:
  - The text editor with its saved size deleted had 4 of 40 bad runs, and the limit was 2. All 4 were
    the first start after the private Shell started, where the editor took 790 to 890 ms to draw.
    The helper hit its 250 ms limit and showed the same empty window that main showed, 250 ms later.
  - The image viewer (eog) had 4 of 40 bad runs: a thin see-through strip along the right edge for
    one frame. The helper samples at 10% to 90% of the width, so it never looked at that strip.
  - The helper hit its own limit 9 times (editor 4, calculator 4, Chrome first start 1). Main does not
    have this limit. In the 8 editor and calculator rounds, main's first run also timed out and showed
    an empty window. The Chrome one was a slow start (852 ms to draw); main's run at the same place
    in that round was a separate start that drew in time.
- Chrome's first start with a 1000 ms limit: 0 of 40 bad runs (main 33 of 40). The cost is time: the
  median reveal moves from 29 ms to 124 ms after the size request, and one run waited 1129 ms.
- On one core (a slow laptop) the helper still waited long enough where a fixed 60 ms did not:
  Chrome already running was bad in 33 of 40 runs with 60 ms and 0 of 40 with the helper, at a
  median reveal of 148.5 ms after the request.
- The probe's own blank test, used by earlier runs, misses many frames a person would see. Earlier
  counts are too low (dated corrections added to `x11-blank-frame-02`).

## Words used here

- **Bad frame**: a frame on screen where at least 10% of the window shows no app content.
- **Helper**: the throwaway program `xready` (scratch only, C with Xlib; not committed).
- **Texture gate**: the existing check that keeps an X11 window hidden until its picture has the
  requested size.
- **Cap**: the most time the extension waits before it shows the window anyway.
- **Run**: one start of one app, one size request, one reveal.
- Labels: MEASURED (we ran it, file named), READ (from code), GUESS (our reasoning, not tested).

## 1. What was built (throwaway, Stage 1)

- `xready` (scratch/root/xready.c in the `spawn-at-blankroot-wt` worktree). It listens to X Damage
  events (X tells it when a window's picture changed), map and size changes. After each, for every
  top-level window not yet ready, it reads 5 strips of XWayland's own window picture, 4 pixels high,
  and checks a 5x5 grid of 4x4 patches inside them. Then it writes `ready/0x<id>` with the size, for
  the window and every window inside it.
- The pixel test it uses, so you can judge it:
  - A patch is **empty** when all 16 pixels are exactly `0x00000000` (see-through) or `0xff000000`
    (black). XWayland's new picture after a resize is one of those in every pixel (MEASURED in
    `x11-blank-frame-02`).
  - Any other pixel counts as drawn. That includes half-see-through shadow, which is black with some
    alpha, so it is not one of the two values.
  - The window is **ready** at a size when at least 20 of the 25 patches are drawn. The patches sit at
    10%, 30%, 50%, 70% and 90% of the width and height.
  - The old picture that the editor and calculator show in a corner fills 9 to 12 patches, so it is
    not taken for content (MEASURED: `...../###../###../###../###..` in the helper log of the smoke).
  - Once ready, a window is not read again until its next size change.
- Guard: the helper refuses to start unless `$DISPLAY` is exactly the private display named in the
  rig's `CURRENT` sandbox, is not the live display from its `live.env`, and its socket is held by the
  private Shell and not by pid 6613. MEASURED: refused `:0`, `:1` and `:3`, accepted the private `:2`.
- The extension hook (a test copy of main's extension): after the texture gate, wait for a ready file
  whose size equals the window's buffer size, then for the next commit after it, or 40 ms. Cap 250 ms
  (1000 ms in the cap-1000 version). No helper running: no wait at all, the same as main.
- Cost of reading: 5 reads per check. MEASURED in the smoke `H2`: 51 checks, median 1.4 ms, 99th
  percentile 19.1 ms, max 19.8 ms. The first version read 25 patches one by one, with a max of 128 ms.
  It was replaced before the batch.
- The helper ran in **both** versions in every batch, so the reading cost was the same for main. Only
  the helper version waited for it.

## 2. Three ways to call a frame bad, and how they disagree

Three tests were applied to every run.

1. The **probe's test** (`probe-runs.csv` column `blank`, used by earlier runs).
2. The **helper's verdict**: the window was shown before the helper saw content at that size.
3. A **stricter pixel test** on every frame the probe captured while the window was shown, for the
   first 400 ms after the reveal. A pixel is empty if it is see-through (alpha under 250), pure black
   (all of R, G, B at most 8), or the GNOME default background colour `#023c88` within 6 per channel.
   A frame is bad at 10% or more empty pixels. A run is bad if any frame is.

The third test is the one used for the success rule, because it does not depend on the helper.

What the contact sheets show (`visual/`; checked by eye on the editor-reset, Chrome first start,
Qt 5 and eog sheets):

- The probe's test misses:
  - a single black frame (Qt 5, Qt 6);
  - a see-through frame one paint after a good one (Chrome);
  - the empty window filled with the GNOME background colour, which the editor and calculator show
    on their first start.

  Over the main runs: the probe found 99 bad of 360; the stricter test found 231 of 400.
- Where the probe and the helper disagreed, the sheets agreed with the helper in every row looked at.
- Where the helper and a person disagree:
  - eog: a thin see-through or blue strip on the right edge for one frame. The helper says clean, a
    person sees the strip. 4 runs with the helper, and main runs too. The stricter test also misses
    the thinnest strips (under 10%).
  - Chrome first start, main round 11 run 1: the helper says shown 98 ms before content, but the
    first shown frame already looks like Chrome. GUESS: the window had drawn at that size earlier, and
    the helper's match took a later size change.
  - Not looked at by eye: the single helper-arm bad runs for Qt 6 (round 13 run 0, 18.5% empty) and
    Chrome already running (round 14 run 4, 25% empty). They are on the sheets.

## 3. Results (MEASURED, `data/runs.csv`)

Bad = the stricter pixel test. Shown = ms from spawn-at's size request to the first frame shown,
median. Every run was checked as XWayland on both sides: GNOME's window said `proto=XWayland`, and
the helper read that X window. 0 runs were discarded.

| App setup | Runs | Bad, main | Bad, helper | Shown main | Shown helper | Added |
|---|---|---|---|---|---|---|
| Text editor, saved size deleted | 40 | 28 | 4 | 82.0 | 103.4 | +21.4 |
| Text editor, one already open | 40 | 20 | 0 | 23.0 | 35.3 | +12.3 |
| Calculator | 80 | 34 | 4 | 84.0 | 93.5 | +9.5 |
| Image viewer eog (GTK 3) | 40 | 13 | 4 | 15.2 | 22.4 | +7.2 |
| Qt 5 Assistant | 40 | 38 | 0 | 10.2 | 27.3 | +17.1 |
| Qt 6 Assistant | 40 | 37 | 1 | 10.6 | 21.7 | +11.1 |
| VS Code (Electron, X11) | 40 | 0 | 0 | 18.6 | 50.5 | +31.9 |
| Chrome, first start | 40 | 33 | 1 | 28.5 | 123.3 | +94.8 |
| Chrome, already running | 40 | 28 | 1 | 28.5 | 42.8 | +14.3 |
| Chrome first start, cap 1000 ms | 40 | (33) | 0 | (28.5) | 123.4 | +94.9 |

Other counts, main against helper:

- Old-size frames (by the probe): 1 against 1, both in the editor with its saved size deleted.
- Wrong final size: calculator 14 of 80 against 14 of 80. No other app ended at a wrong size.
- Texture gate caps: 7 against 5 in the 360-run batch.
- Helper caps: 9 in all: editor 4, calculator 4 (all in rounds 15 to 18), Chrome first start 1.
  The 8 editor and calculator ones were run 0, the first start after the private Shell started; the
  app took 790 to 930 ms to draw. In those 8 rounds main's run 0 hit its own gate cap too and showed
  the empty window at about 257 ms. The Chrome one was run 1 of round 11 (852 ms to draw); main's run
  1 there was a separate start that drew in time.

VS Code: neither version had a bad frame. The helper adds 32 ms there because VS Code's window was
already drawn at the right size when the request came, and the hook still waits for the next commit
or 40 ms. GUESS: revealing at once when the ready file already matches would remove most of that.

## 4. The success rule (set before the run) and the result

| Rule | Result | Pass? |
|---|---|---|
| Bad runs at most 2 of 40 per app family | editor-reset 4 of 40, eog 4 of 40; calculator 4 of 80 (2 per 40); all others 0 or 1 | **No** |
| No new old-size frames | 1 against 1 (one-core check: 2 against 1, see section 6) | Yes here, no on one core |
| No more wrong final sizes than main | 14 against 14 of 80 | Yes |
| No new cap hits | 9 helper caps; in 8 of them main's run also capped | **No** |
| Median added delay under 20 ms on warm cells | editor one open +12.3, Chrome already running +14.3 | Yes |

The prototype failed, so Stage 2 (building it into spawn-at) was not started, as the job said.

## 5. Chrome's first start with a raised cap

- Cap 250 ms: 1 of 40 bad (the cap run, shown at 411 ms, content at 852 ms).
- Cap 1000 ms: 0 of 40 bad. Median shown 123.4 ms, max 1129.4 ms; one run hit the cap.
- Visible cost for the user: Chrome's first window appears about 95 ms later at the median (29 ms to
  124 ms after the size request), and up to about 1.1 s later in the worst run. Without the wait, 33 of
  40 first starts show an empty or see-through window first.
- The owner decides the default; nothing was chosen here.

## 6. Slow laptop (one core)

The private Shell, with all its threads, ran on CPU 0 at nice 10; Xwayland, the helper and the apps
inherited CPU 0. Three versions in turns: main, the fixed 60 ms wait (`wait.x11_settle_ms 60`) and
the helper. 40 runs each. MEASURED, `data/slow-runs.csv`. Bad = the stricter pixel test.

| App setup | Bad main | Bad 60 ms | Bad helper | Shown main | Shown 60 ms | Shown helper |
|---|---|---|---|---|---|---|
| Text editor, saved size deleted | 25 | 2 | 4 | 88.9 | 143.9 | 98.4 |
| Qt 5 Assistant | 39 | 0 | 0 | 24.3 | 81.8 | 49.8 |
| Chrome, already running | 40 | 33 | 0 | 32.1 | 90.5 | 148.5 |
| All | 104 of 120 | 35 of 120 | 4 of 120 | | | |

- Yes, on one core the helper still waits long enough where the fixed 60 ms does not: Chrome already
  running was bad in 33 of 40 runs with 60 ms, and 0 of 40 with the helper. The cost there is time:
  the median reveal is 148.5 ms after the request, against 90.5 ms with 60 ms and 32.1 ms on main.
- The helper's 4 editor runs were again the first start after the Shell started; all 4 hit its cap.
- Old-size frames (by the probe), editor: main 1, 60 ms 0, helper 2. This is one more than main, and
  it would break the "no new old-size frames" rule here too. Not looked at by eye.
- Wrong final sizes: 0 in every version.

## 7. What would fix the two failures (GUESS, not run)

- Sample the edges too (for example at 2% and 98% of the width and height) so the eog strip counts as
  not drawn.
- For a window whose app is still starting: a longer cap (the 1000 ms cap removed the one Chrome cap
  run), or no reveal-by-cap while the helper sees an empty picture. Either costs time only where main
  already shows an empty window.
- Reveal at once when the ready file already matches at the start of the wait (VS Code, +32 ms today).

## 8. Dead ends

- Reading 25 separate 4x4 patches per check: 99th percentile 53 ms, max 128 ms per check while
  XWayland was busy (smoke `H1`). Five full-width strips: max 19.8 ms.
- Counting a patch as drawn only when some pixel's RGB is not 0: the calculator's real picture had 12
  of 25 such patches (shadow is black with alpha), so it never became ready (smoke `H1`).
- The probe's own blank test as the judge of a flash: it misses one-frame flashes (section 2).

## 9. Not run

- Real Xorg (later, on the old laptop), a real screen, other GNOME versions, the legacy extension.
- Tauri: not installed, and nothing was installed.
- Showing the private screen live on the owner's desktop: no installed tool could do it read-only
  (gnome-remote-desktop needs settings on the live session; the private session has no PipeWire).
- No continuous screen recording of the private screen exists. The videos are built from the probe's
  captures of each paint, each held for its real duration times 10.
- Stage 2: not started, because the prototype failed the rule.

## 10. Not sure

- Why the first app start after the private Shell starts takes 750 to 930 ms to draw. GUESS: cold
  font and icon caches in the new session. A real desktop may not see this as often.
- Whether the 10% threshold of the stricter test is right for every app. eog's dark viewer and thin
  strips sit near it.
- The Chrome first-start row where the helper's timing looks wrong (section 2).

## Corrections

- x11-blank-frame-02 (on PR #106's branch): its blank counts come from the probe's own test, which
  misses many bad frames. Dated line added under "In short" and in its Corrections.
