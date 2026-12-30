---
title: "6.62 Did the December cleanup of the code change what spawn-at does?"
---

**Status:** closed

**Run date:** 2026-12-30

## Summary

**What we asked.** We removed unused code, split three large files, moved tests into their own files
and added comments. None of that was meant to change what `spawn-at` does. Did it?

**What we did.** We ran every test before the first change and again after the last one. We compared
the list of test names, the text of every `--help`, and the fixture files. The tests ran in a
temporary home folder with no screen. Nothing was installed.

**What we found and how sure we are.** All tests pass, and the `--help` text is the same. One test
fewer runs, because the two text strings it checked were unused and are gone. We are fairly sure the
program behaves the same, but nothing was tried on a real desktop.

## Result

| Check | Before | After |
| :-- | :-- | :-- |
| Tests of `spawn-at`, its core and the repository tools | 772 passed, 0 failed | 771 passed, 0 failed |
| Tests of the test tool | 639 passed, 5 ignored | 639 passed, 5 ignored |
| Node tests of the extension and installer | 305 passed | 305 passed |
| Test names in 32 test programs | 1416 | 1415 |
| `--help` texts that differ, of 32 | - | 0 |
| Fixture and golden files that differ, of 132 | - | 0 |

## What it means

- Nothing you do with `spawn-at` should look or work differently.
- No extension file was changed, so there is no need to log out after the next update.

## Not sure

- A text check covers the files that conflict with other open work. No merged copy of that work was
  compiled.

## Not run

- A real desktop: no install, no GNOME Shell, no X11 or Sway window.
- Five tests that need a display or a private Sway.
- Windows and macOS builds on the test laptop, and other GNOME versions.

## Corrections

none

## Files

- [README](https://github.com/harshp2008/spawn-at/blob/main/docs/evidence/cleanup-2026-12/README.md)
- [findings](https://github.com/harshp2008/spawn-at/blob/main/docs/evidence/cleanup-2026-12/findings.md)
- [raw data](https://github.com/harshp2008/spawn-at/tree/main/docs/evidence/cleanup-2026-12/data)

## Sources

- `docs/TEST_LOG.md`, section 6.62
- `docs/evidence/cleanup-2026-12/findings.md`
