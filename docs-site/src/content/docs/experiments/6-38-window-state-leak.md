---
title: "6.38 Does the extension keep closed windows in memory?"
---

**Status:** open. The fix is written and tested, but it has not been loaded in a live session yet.

**What we asked.** The owner's GNOME Shell grew to 2.1 GB after 4.5 days and froze for about a
second every 11 seconds. Does spawn-at's extension hold on to windows after they close?

**What we did.** We read both copies of the extension (modern for GNOME 45 and later, legacy for
GNOME 42 to 44). The extension keeps a small record for each window: whether it was placed, which
placement it got, and some signal connections. It added a record for every window it saw, and
nothing ever removed one, so every closed window stayed in memory until GNOME Shell stopped. We
changed both copies to remove the record when the window closes, and wrote 14 tests.

**What we found and how sure we are.** All tests pass, old and new. The fix is certain to stop
the records from piling up (MEASURED in the tests: 500 windows opened and closed leave 0 records).
How much of the 2.1 GB came from this is not measured yet.

## Result

| Check | With the fix | Before (`main`) |
| :-- | :-: | :-: |
| JavaScript tests (`node --test tests/*.js`) | 275 of 275 pass | 261 of 261 pass |
| New tests, 7 per copy | 14 of 14 pass | not present |
| Records left after 500 windows open and close | 0 | 500 (READ: nothing deleted them) |
| Rust tests (`cargo test`) | 734 pass, 0 fail | not re-run |
| `cargo fmt --check`, `cargo clippy` | clean | not re-run |

## What it means

- Closing a window now frees spawn-at's record of it. The extension no longer grows with every
  window you open.
- **Window names and targeting work as before.** spawn-at finds a window to move, focus or close
  by looking at the windows that are open now (by id, pid, class or app id), not at these records.
  A name you give with `spawn` is kept in a separate list that already worked this way. A test
  arms a name, opens a window, closes it, arms the name again and checks that the next window is
  still claimed.
- A window that is still open keeps its record, so it is never placed twice.
- Turning the extension off now also drops every record and its signal connections. Before, a
  pending "wait for the window's class" check could still run after the extension was turned off.

## Not sure

- How much memory one closed window held. Not measured.
- Whether the freezes came from this, from a separate error loop in another extension (Top Bar
  Organizer logged about 10,800 errors on 12 December), or from both.
- The tests run under node with stand-in windows, not inside GNOME Shell.

## Not run

- The fixed extension has not been loaded in a live or private GNOME Shell. The live session still
  runs the older extension.
- No before-and-after memory measurement yet. A logger samples GNOME Shell's memory every 4.5
  minutes and keeps running for 2 to 3 days.
- The legacy copy was not run on a GNOME 42 to 44 Shell.

## How to undo

The change is only on the branch `fix/window-state-leak`; nothing is installed. To drop it, delete
the branch. After a merge, revert its two commits (`301e1ab` fix and `d000600` tests).

## Corrections

None.

## Sources

- `docs/evidence/window-state-leak-01/README.md`: setup and what was not changed
- `docs/evidence/window-state-leak-01/findings.md`: the change, the tests, MEASURED / READ / GUESS
- `docs/evidence/window-state-leak-01/data/`: raw test output, the memory log, file hashes
- `docs/TEST_LOG.md`, section 6.38
