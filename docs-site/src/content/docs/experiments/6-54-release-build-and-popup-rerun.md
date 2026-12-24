---
title: "6.54 Do the updater fixes hold in a release build, and does a popup run twice still wait 4 s?"
---

**Status:** closed

**Run date:** 2026-12-24

## Summary

**What we asked.** Six command line fixes were written and tested in development builds. Do the tests
still pass in a release build? And issue #92: when a popup is already open and you run it again,
`spawn-at` waited 4 seconds, and could name the wrong window as the one it reused. Is that fixed?

**What we did.** We built a release copy with a version tag in a throwaway repository and ran the
tests there. For #92 we started a private GNOME Shell 46 with no screen, separate from the desktop in
use, and ran `spawn-at` before and after the fix against small test apps of our own. Then we ran the
release workflow on GitHub without publishing.

**What we found and how sure we are.** All 1411 Rust tests pass in the release build. A popup that
declares it has only one window now returns after about 2.2 s instead of 4.1 s (10 of 10 runs each).
A window whose title only mentions a command is no longer reported as reused (0 of 3, was 3 of 3).
The popup figures come from one laptop and our own test popup, not from a real app.

## Result

| Case | Before | After |
| :-- | :-- | :-- |
| A window title shows the command, and the command opens nothing | 3 of 3 name that window as reused | 0 of 3 |
| Popup that declares one window, run again while open | 4051 ms mean, 10 of 10 reused | 2224 ms mean, 10 of 10 reused |
| The same popup without the declaration | not run | 4058 ms, 1 run |
| App without it opens a later window (after 0.5, 2.5, 3.5 s) | 3 of 3 placed | 3 of 3 placed |

| Release check | Result |
| :-- | :-- |
| Tests in a tagged copy with `--release` | 1411 passed, 0 failed, 5 ignored |
| Node tests | 293 passed, 0 failed |
| Release workflow dry run on GitHub | success, nothing published |
| Documentation site build | success, no broken internal link |

## What it means

- An app "declares one window" when its desktop file (the file that puts it in the app menu) has
  `SingleMainWindow=true` or `X-GNOME-SingleWindow=true`.
- If your popup declares it, running it again while it is open takes about half as long.
- If it does not, the wait stays at 4 s. That is deliberate: some programs hand the request to the
  open copy and show the new window a few seconds later, and a shorter wait would miss it.
- When no window appears, `spawn-at` now says so instead of naming your terminal.

## Not sure

- The first of the two waits is still there, so a popup rerun cannot drop below about 2 s.
- A real app may take longer than our test app to hand over. If it has not exited after 2 s, both
  waits run as before.

## Not run

- The real clipboard popup that the issue was found with. Its desktop file on this laptop does not
  declare one window, so by reading the code it still takes 4 s.
- The extension for GNOME 42 to 44, X11 and XWayland apps, other GNOME versions, a real login session.
- A real upgrade from a release that publishes `SHA256SUMS`. No such release exists yet.

## Corrections

none

## Files

- [README](https://github.com/harshp2008/spawn-at/blob/main/docs/evidence/cli-updater-batch-02/README.md)
- [findings](https://github.com/harshp2008/spawn-at/blob/main/docs/evidence/cli-updater-batch-02/findings.md)
- [raw data](https://github.com/harshp2008/spawn-at/tree/main/docs/evidence/cli-updater-batch-02/data)

## Sources

- `docs/TEST_LOG.md`, section 6.54
- `docs/evidence/cli-updater-batch-02/findings.md`
- `src/commands/spawn.rs`, `src/commands/mod.rs` (`find_reused_window`), `src/platform/linux/xdg.rs`
  (`declares_single_window`)
