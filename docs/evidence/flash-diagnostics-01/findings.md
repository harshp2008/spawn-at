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

- `flash_compare.js` (per-pixel test, pure, 42 node tests with the five planted flashes of the
  25 Dec proof at 640x480, 1100x760 and 1920x1080, all found; identical and +20 noise pictures
  clean). Commits `5b353a1`, `0309f27`.
- `flash_watch.js` (watch lifecycle, 14 node tests with a fake host). Commit `1badc8f`.
- Extension wiring, protocol 8, `flash_capture.js` (Shell calls), 7 node wiring tests.
  Commit `3b782f8`.
- `spawn-at-core::flash_watch` (records, /proc parsing, cause guess, summary; 16 Rust tests) and
  the shared result fixtures with a node contract test. Commit `643e1c1`.

- CLI: `src/flash_watch.rs` (folder, consent, pending, collect, machine facts; 14 tests),
  `src/commands/flash_watch.rs` (on/off/status/list/summary/delete and the install question;
  7 tests), the spawn hook. Commit `aa0d58d`. `cargo test -p spawn-at`: 531 unit tests passed,
  plus 7 integration binaries (10, 7, 1, 19, 3, 8, 1), 0 failed (MEASURED, 25 Dec ~23:30 IST).
  Node, at `3b782f8`: 356 of 356 passed.

### To do (next session; the usage limit cut this one)

- Run clippy (`--workspace --all-targets` with the verify features) and the verify tests; not
  run after `aa0d58d`.
- Rig run in a private headless Shell with the real CLI and extension: clean, late white, small
  patch, black, animated test windows; watch on and off.
- Cost: Shell CPU and RSS per spawn, watch on against off (set the QUIET file first).
- The NOTICE text should then name the measured cost.
- Sending options write-up (TV box over the tailnet, public endpoint, manual report file).
- The question at `spawn-at install`.
- Rig tests in a private Shell: clean, late white, small patch, black, animated windows.
- Cost: CPU, memory and delay, watch on against off.
- Docs page, sending options, README, CHANGELOG, TEST_LOG, KNOWLEDGE, INDEX.

### Bugs

- B1 (found and fixed in this run, never shipped): the 46 px top band covered the whole of a
  window lower than 47 px, so every picture of it compared as clean. Found by a node test whose
  fake picture was 40x30. Fixed in `0309f27`: at most a quarter of the height is skipped.

### Choices (each with its undo)

- C1. The per-pixel test runs inside the extension (JavaScript), on pictures shrunk to at most
  480 px a side, not in the CLI. Why: the pictures then never leave the Shell's memory, so no
  screenshot is ever written to disk. Undo: drop `flash_compare.js` and send pictures out; not
  advised for privacy.
- C2. Thresholds copied from the 25 Dec `strict.py` (24 of 255 per channel, one 4x4 block, a
  46 px top band). Undo: change `RULE` in `flash_compare.js`; the node tests name each value.
- C3. A watch ends after 150 ms with no redraw (earliest 500 ms, latest 1500 ms after the
  reveal); at most 8 pictures, at most 4 windows at once. Undo: `WATCH` in `flash_watch.js`.
- C4. The opt-in is its own consent file, `$XDG_STATE_HOME/spawn-at/flash-watch/consent.json`,
  not a key of `config.toml`. Why: "off" and "delete everything" are then one file and one
  folder, and the consent names the version of the notice the user agreed to. Undo: add a
  `Key` in `settings.rs` and read it instead.
- C5. The extension's protocol goes from 7 to 8. An older extension drops the key and watches
  nothing; the CLI then records `no_result` after 2 minutes. Undo: revert `3b782f8`.
- C6. Window kinds the watch cannot judge are named, never counted as flash or clean:
  still redrawing at the end, dark or see-through with no change, closed during the watch,
  pictures that failed. Undo: none needed; it only adds a verdict.

## Spike numbers (MEASURED, `data/spike-capture.jsonl`)

`paint_to_content` with a clip rectangle returned a 28x188 texture for a 640x480 frame, so the
clip is not in the units we expected. Without a clip it returns the whole buffer (668x509 with the
shadow), and `composite_to_stream` crops the frame out of it. The time from the call to the
finished picture (PNG made in memory, then thrown away) was about 11 to 14 ms for 640x480 and 48 to
62 ms for 1600x1000, plus 1.6 to 5 ms to shrink it. That is wall time, not CPU time on the Shell's
main thread; the CPU cost is measured later in this run.
