---
title: "6.61 Is what people now download as 0.2.5 the build that was tested?"
---

**Status:** closed

**Run date:** 2026-12-30

## Summary

**What we asked.** Version 0.2.5 fixes two GNOME Shell crashes. After merging and tagging it, does
the published download match what was tested?

**What we did.** We ran all tests on the branch, merged it, tagged `v0.2.5` and let the release
workflow publish. Then we downloaded the files into a throwaway folder and checked them.

**What we found and how sure we are.** Yes, for the files themselves. The download matches its
checksum, the binary says `spawn-at 0.2.5`, and it contains the crash fix. Nothing was installed, so
we did not see 0.2.5 running on a desktop.

## Result

| Check | Result |
| :-- | :-- |
| Rust tests before the merge | 1411 passed, 0 failed, 5 ignored |
| Node tests before the merge | 305 of 305 |
| Downloaded archive against `SHA256SUMS` | matches |
| Version printed by the published binary | `spawn-at 0.2.5` |
| What `install.sh` picks with no version | `v0.2.5` |

## What it means

Run the install command, then log out and back in:

```bash
curl -fsSL https://raw.githubusercontent.com/harshp2008/spawn-at/main/install.sh | bash
```

To go back to 0.2.4, add `-s -- --version v0.2.4` after `bash`. The installer then asks what to do,
and its default keeps 0.2.5. Choose "Downgrade in place". We read this in the code of 0.2.4 and did
not run it.

## Not sure

- How 0.2.5 behaves in a real login session. It was not run in one.

## Not run

- An install, an upgrade, a downgrade or a log-out.
- GNOME Shell of any kind. The crash counts in the [release notes](/spawn-at/release-notes/0-2-5/)
  come from an earlier run with the same extension files.
- Xorg, other GNOME versions and the extension for GNOME 42 to 44.

## Corrections

none

## Files

Evidence folder:
[docs/evidence/release-0-2-5-publish](https://github.com/harshp2008/spawn-at/tree/main/docs/evidence/release-0-2-5-publish)
(`README.md`, `findings.md` and the raw `data/`).

## Sources

- `docs/TEST_LOG.md` (section 6.61)
- `docs/evidence/release-0-2-5-publish/findings.md`
- `src/platform/upgrade.rs` at `v0.2.4` (the downgrade question)
