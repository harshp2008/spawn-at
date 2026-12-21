# X11 content helper: progress and run record (CC-X11-XWATCH-HELPER-01)

Kept short so the work survives an interruption. Newest stage last.

## Stage 1: prototype (2026-12-21, done)

- Helper `xready`: throwaway C in the gitignored `scratch/root/` of the `spawn-at-blankroot-wt`
  worktree. It reads 5 strips of XWayland's own window picture, a 5x5 grid of 4x4 patches, after
  damage, a map or a size change. Empty patch = every pixel exactly `0x00000000` or `0xff000000`.
  It counts as ready at 20 of 25 drawn patches, and writes `ready/0x<xid>` with the size.
  - Correction (2026-12-21): an earlier version of this file said "a patch counts as drawn when any
    pixel's RGB is not 0". That rule was replaced after the smoke, because shadow pixels are black
    with alpha.
- Guard: it refuses unless `$DISPLAY` is the private display named in the rig's `CURRENT` sandbox,
  is not the live one, and its socket is held by the private Shell, not pid 6613. MEASURED: it
  refused `:0`, `:1` and `:3`, and accepted `:2`. The first version wrongly looked for an Xwayland
  process (the private Shell holds the socket itself) and refused the private display too.
- Extension hook (throwaway copy of main): after the texture gate, wait for a ready file at the
  buffer size, then the next commit or 40 ms. Cap 250 ms (1000 ms in the K version). No helper
  means no wait.
- Stop rule event: 5 Mutter monitor assertions at 12:48:36 to 37 in the live Shell, before anything
  of ours ran. The owner's uscreen virtual monitor went away. The owner said to treat them as
  unrelated and added them to the known list (bursts only, pid unchanged).
- Batches (one chain, 13:04 to 16:17): 9 cells x 40 runs main and helper, calculator 80, Chrome
  first start with cap 1000, one-core check (main, 60 ms, helper) x 3 cells x 40. Isolation OK
  after every cell.
- Result: failed the rule set in advance (`docs/evidence/x11-blank-frame-03/findings.md` section 4).

## Stage 2: not started

The prototype failed, so nothing was built into spawn-at, no config switch, and there is no revert
commit to make. Untried fixes are in findings section 7. The owner decides whether to try them.
