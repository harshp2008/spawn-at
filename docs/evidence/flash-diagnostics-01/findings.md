# FLASH-DIAGNOSTICS-01 findings

**Status:** open. **Run date:** 2026-12-25.

## The question

Harsh asked (25 Dec, 18:21 IST) for a diagnostic that runs in the background while people use
spawn-at on their own computers. It is opt-in. It records when a window flashes and when it does
not, with the computer's facts (CPU, RAM, swap, load) at that moment, so we learn whether
"no flash" holds in real use and not only in our test rig. Nothing is sent anywhere yet.

## Prerequisite

This run is meant to build on `spawn-at-03-finish` (the stricter per-pixel test). Its two pull
requests, #111 (`exp/x11-marker-03`, docs) and #112 (`feat/x11-marker-gate`), are **still unmerged
drafts**. Its per-pixel test is a throwaway script (`strict.py`, in that run's gitignored
`scratch/`), not code in the repository. So this run starts from `origin/main` and writes its own
version of the same method into the extension. It does not need either PR. NEEDS_HARSH: see the
end of this file.

## Running lists

### Done

- Spike: a Shell extension can read a window's own pixels after it is shown, inside a private
  headless GNOME Shell 50.1, with `Meta.WindowActor.paint_to_content(null)` and
  `Shell.Screenshot.composite_to_stream`. MEASURED, `data/spike-capture.jsonl`: 6 test windows
  (clean, late white, black; 640x480 and 1600x1000), 0 errors, no Shell crash. The late-white
  window's first capture had a mean red of 252 and the later one 73, so the white first frame is
  visible to this method.

### To do

- Pure comparison module (JavaScript, node tests, planted flashes).
- Extension: watch after the reveal, write a local result file.
- CLI: opt-in setting, records, system facts, `spawn-at flash-watch` commands.
- The question at `spawn-at install`.
- Rig tests in a private Shell: clean, late white, small patch, black, animated windows.
- Cost: CPU, memory and delay, watch on against off.
- Docs page, sending options, README, CHANGELOG, TEST_LOG, KNOWLEDGE, INDEX.

### Bugs

- none yet

## Spike numbers (MEASURED, `data/spike-capture.jsonl`)

`paint_to_content` with a clip rectangle returned a 28x188 texture for a 640x480 frame, so the
clip is not in the units we expected. Without a clip it returns the whole buffer (668x509 with the
shadow), and `composite_to_stream` crops the frame out of it. The time from the call to the
finished picture (PNG made in memory, then thrown away) was about 11 to 14 ms for 640x480 and 48 to
62 ms for 1600x1000, plus 1.6 to 5 ms to shrink it. That is wall time, not CPU time on the Shell's
main thread; the CPU cost is measured later in this run.
