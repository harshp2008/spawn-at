# WINDOW-STATE-LEAK-02: findings

Labels: **MEASURED** = run or read off the machine in this run, output in `data/`. **READ** = read in
the code. **GUESS** = reasoning, not checked.

## Verdict

The fix does what it says, and no bug was found in it. All tests pass on both branches. The fixed
file is installed, and GNOME Shell has been restarted since, so the fix is in use on the owner's
laptop. Whether it lowers memory use or stops the freezes is still **not measured**.

## Review of the code (READ)

Both copies of `extension.js` have the same 36 added lines, on both branches.

| Question | Answer |
| :-- | :-- |
| Is the "window closed" handler connected once per window? | Yes. `_getState` connects it only when it creates a record |
| Is it disconnected when the record goes? | Yes, in `_forgetWindow` and in `disable()` |
| Can a late call bring a record back? | No. `_closedWindows` is checked before a record is stored |
| Does `disable()` clear everything? | Yes: every record's handlers, then the map |
| Is `_heldWindows` cleaned? | Yes, on close and in `disable()` |
| Does anything change for a window that stays open? | No. The record lives as long as the window, so a window is still placed only once |

Two small things, neither a bug to fix now:

- A late call for a closed window gets an empty record, so `_claimInstructions` could in theory hand a
  waiting placement to it. Every caller was read: they run only on "window created", "window mapped"
  and the two class-change signals, and the last two are disconnected on close. GUESS: this cannot
  happen in practice.
- `_handleWindowCreated` still connects its own "window closed" handler for windows that no placement
  claimed. It now repeats work that `_forgetWindow` does. It is harmless.

## Tests (MEASURED)

| Check | `main` `0305097` | `fix/window-state-leak` `1dc14f0` | `fix/window-state-leak-on-gate` `bee8d04` |
| :-- | :-: | :-: | :-: |
| `node --test tests/*.js` | 261 pass, 0 fail | 275 pass, 0 fail | 290 pass, 0 fail |
| of which the new file | not present | 14 | 14 |
| `cargo test --locked -p spawn-at` | not run | 529 pass, 0 fail | 529 pass, 0 fail |
| `cargo test --locked -p spawn-at-core` | not run | 64 pass, 0 fail | 64 pass, 0 fail |
| `cargo test --locked -p xtask` | not run | 141 pass, 0 fail | 141 pass, 0 fail |
| `cargo fmt --check` | not run | clean | clean |
| `cargo clippy --locked --all-targets -- -D warnings` | not run | clean | clean |

261 + 14 = 275. Without the new file the second branch has 276, and 276 + 14 = 290.

## The live machine (MEASURED, `data/live-state.txt`)

- The installed `extension.js` has sha256 `413a9ee…`, the same as `fix/window-state-leak-on-gate`.
- It was written on 2026-12-17 at 01:51 IST. GNOME Shell (pid 6613) started on 2026-12-18 at 15:27
  IST. So the Shell started with the fixed file in place. The extension did run in that Shell: it wrote
  lines to the journal on 2026-12-18 at 17:08.
- The Shell used 1,047 MB after 43 hours. This is one sample. It is not a result: there is no sample
  of the old code after 43 hours, and the sessions had different windows and work in them.
- The memory log stopped on 2026-12-17 at 11:12 IST, when the laptop restarted. All of its 120 samples
  are from the old code, so it holds no "after" figures. Over those 10 hours memory did not grow: 437 MB
  at the start, 434 MB at the end, 457 MB at the highest.

## What could explain the freezes instead

Another extension, Top Bar Organizer, logged the same error 10,978 times in the session that reached
2.1 GB, and 2,223 times in the session before. It has logged it 0 times in the 3 sessions since
2026-12-17 01:02. So that error loop stopped at about the same time as this fix went in. If the laptop
feels better now, that does not show which of the two did it.

## Journal lines that are on the stop list

The rules say to stop on a Mutter window assertion or a journal line that names spawn-at. Both kinds
are in the journal. None appeared during this run, so the run went on. The reasons:

- `meta_window_set_stack_position_no_sync: assertion 'window->stack_position >= 0' failed`: 26 times in
  this session, the last on 2026-12-18 at 21:14. It was there before the fix too: 112 times in the
  session of 2026-12-12 to 2026-12-17. `x11-flash-02/live-inventory.md` already lists it as happening
  every day.
- `[spawn-at] Window is oversized (960x1040)`: 321 times in 15 seconds on 2026-12-18 at 17:08, about 21
  a second, and in none of the 4 sessions before. The line is a notice, not an error. `_applyAnchoredPosition` writes it each
  time it places a window that does not fit inside its margins. The fix does not touch that function.
  Not checked: what asked for the placements. Writing the same line 321 times is noise worth a later
  look.

Added later on 2026-12-20: both are now traced in
[`post-merge-cleanup-01`](../post-merge-cleanup-01/findings.md). A test script asked for the 321
placements. The memory logger stopped with the restart at 11:15 IST (its last sample is from 11:12), and
it has not been started again.

## Corrections to window-state-leak-01

- "Not merged and not deployed, so nothing on the machine changed" was wrong once the file was
  installed at 01:51 IST on 2026-12-17. A dated note was added there.
- "The logger keeps running for 2 to 3 days" was wrong. It stopped at the restart on 2026-12-17.
- "The fixed extension has not been loaded in a live session" was true when written. It has been since.
- The site page said the fix is "certain" to stop the records piling up. That was shown with stand-in
  windows under node, not in GNOME Shell. A dated note was added there.

## Not sure

- How much memory one closed window held.
- What caused the 2.1 GB and the freezes.

## Not run

- A before-and-after memory measurement. It needs the memory log to run again for some days.
- Anything in a private GNOME Shell, and the legacy copy on GNOME 42 to 44.
- `cargo test -p spawn-at-verify`. The change has no Rust code; CI runs these tests.
- The Rust checks on `main`.

## How to undo

- **On the laptop:** copy `~/.local/share/spawn-at-backups/2026-12-17-window-state-leak/extension.js.before`
  back to `~/.local/share/gnome-shell/extensions/spawn-at@harsh.local/extension.js`, then log out.
- **In the code, after a merge:** `git revert d000600 301e1ab`.
