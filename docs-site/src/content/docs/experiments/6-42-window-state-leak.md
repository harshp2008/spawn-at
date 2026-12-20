---
title: "6.42 Does the extension keep closed windows in memory?"
---

**Status:** open. The fix is written, tested and in use on the owner's machine. Its effect on memory
is not measured yet. The text below is from 2026-12-17; the corrections at the end are newer.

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

- The fixed extension has not run yet. It is installed, but the live session still runs the older
  code until the next log-out.
- No before-and-after memory measurement yet. A logger samples GNOME Shell's memory every 4.5
  minutes and keeps running for 2 to 3 days.
- The legacy copy was not run on a GNOME 42 to 44 Shell.

## Installed on the owner's machine

On 2026-12-17 at 01:51 IST, with the owner's yes, one file was replaced:

| Item | Value |
| :-- | :-- |
| File replaced | `~/.local/share/gnome-shell/extensions/spawn-at@harsh.local/extension.js` |
| Backup of the old file | `~/.local/share/spawn-at-backups/2026-12-17-window-state-leak/extension.js.before` (sha256 `8b176b…`) |
| New file | from branch `fix/window-state-leak-on-gate` (sha256 `413a9ee…`) |
| Why that branch | the installed extension was the texture-gate build (`fix/x11-texture-gate`, `d5b9464`), not `main`. The fix was copied onto that build so nothing else changed: the new file has the same 36 added lines and no removed ones, and every other file of the extension is unchanged. 290 of 290 JavaScript tests pass on that branch |
| When it takes effect | at the next log-out and log-in. GNOME Shell on Wayland does not reload an extension's code while it runs |

## How to undo

- **On the machine:** copy the backup back, then log out and in.

  ```sh
  cp ~/.local/share/spawn-at-backups/2026-12-17-window-state-leak/extension.js.before \
     ~/.local/share/gnome-shell/extensions/spawn-at@harsh.local/extension.js
  ```

- **In the code:** the change is only on the branches `fix/window-state-leak` and
  `fix/window-state-leak-on-gate`; nothing is pushed or merged. To drop it, delete the branches.
  After a merge, revert the fix and test commits (`301e1ab` and `d000600` on the first branch).

## Corrections

**Correction (2026-12-20).** The summary says the fix is "certain" to stop the records piling up. That
is too strong. It was shown with stand-in windows under node, not inside GNOME Shell.

**Correction (2026-12-20).** "The fixed extension has not run yet" is out of date. GNOME Shell was
started again on 2026-12-18 at 15:27 IST with the fixed file in place (MEASURED,
`docs/evidence/window-state-leak-02/data/live-state.txt`).

**Correction (2026-12-20).** The memory log did not keep running for 2 to 3 days. It stopped when the
laptop restarted on 2026-12-17 at 11:12 IST, so it has no samples of the fixed extension. There is
still no before-and-after figure.

**Correction (2026-12-20, later the same day).** The restart was at 11:15 IST. 11:12 was the time of the
last sample. The memory log has not been started again, so nothing is measuring the fixed extension now.
Each sample also asks GNOME Shell for its list of windows, and the check was only allowed to start a log
that leaves the Shell alone (MEASURED, `docs/evidence/post-merge-cleanup-01/data/logger.txt`).

**Added 2026-12-21.** A different sampler that only reads `/proc` has been running since 2026-12-20
11:29 IST. Its numbers have not been analysed yet.

**Added (2026-12-20).** The Top Bar Organizer error was logged 10,978 times in the session that reached
2.1 GB, and 0 times in the 3 sessions after it (MEASURED, same file). Both suspects went away at about
the same time, so a calmer laptop now does not show which one was the cause.

## Sources

- `docs/evidence/window-state-leak-01/README.md`: setup and what was not changed
- `docs/evidence/window-state-leak-01/findings.md`: the change, the tests, MEASURED / READ / GUESS
- `docs/evidence/window-state-leak-01/data/`: raw test output, the memory log, file hashes
- `docs/evidence/window-state-leak-02/`: the check of 2026-12-20, with the source of the corrections
- `docs/TEST_LOG.md`, sections 6.42 and 6.43
