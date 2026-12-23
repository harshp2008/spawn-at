# X11 content helper, round 2: progress and run record (CC-X11-XWATCH-HELPER-02)

Model Claude Opus 5.5. Branch `docs/x11-xwatch-helper-02`, first commit on top of `1082f9d`
(PR #107's head). Kept short so the work survives an interruption. Newest stage last.

Note (2026-12-23): the experiment record is `2026-12-21-x11-xwatch-helper-02.md`. It ran on the main
laptop. It adds that the private Shell crash also logged `meta_window_get_workspaces: code should not
be reached`, and that cap tiers 1000, 1500 and 4000 ms had finished.

## Task A (2026-12-21 17:13 to 17:20, done)

- 10 runs per version on ffplay showing a black source, kitty with a fully clear background, and xterm
  on black. The grid helper hit its cap in 30 of 30 runs; main never waited. The grid test calls
  black and see-through real content "empty". Gate met: Task E was built.

## Task E, noise marker (17:20 to 18:00, smoke only)

- `xnoise` (scratch, C): under a server grab, writes per-run pseudo-random opaque pixels (seed =
  monotonic ns, logged) only into the 45 sampled 4x4 patches, and only into pixels that are exactly
  `0x00000000` or `0xff000000`; keeps the originals; a patch is app-drawn when any pixel differs
  from our noise; ready at 43 of 45; restores every remaining noise pixel to its exact original
  value under a grab before it writes the ready file, and on every resize. Then it copies one pixel
  onto itself so XWayland commits; the extension reveals on the first commit after the ready time.
- Changed from the owner's design: noise only in the sampled patches, not the whole window. Whole
  window fill cost 22 to 42 ms under the grab on a 1900x1003 window and delayed its reveal by about
  80 ms (smoke X43).
- Bugs found in smoke: double fill of a client that Mutter later framed (fixed: a framed client is no
  longer a top-level, and a target filled at its size is not filled again); copied old noise after a
  resize (fixed: restore at the old geometry first); 45 separate patch reads cost 225 to 263 ms
  (fixed: 9 strip reads); the 40 ms reveal fallback could show an older commit (removed).
- Guard: refused `:0` and `:1` with no rig (exit 4); same code as `xready`, which accepted only `:2`.

## STOPPED 19:59: live GNOME Shell crashed

- MEASURED (journal): live gnome-shell pid 6613 logged an X error `BadWindow`, request_code 25
  (SendEvent), then "GNOME Shell crashed with signal 5" at 19:35:59; systemd marked it core-dump at
  19:40:31 and started a new Shell (pid 255389, 19:42:59). Found by the isolation check before batch
  G47, which did not start. Cause not known; not investigated further, per the stop rule.
- At 19:35 no rig batch ran. Running: the offline frame checker `noiseseen.py` (reads PNG files
  only) and a private headless Shell, pid 138393, started 18:58:49 by the chain and left running
  when I stopped the chain at round 52.
- Task E result before the stop: our noise reached the screen in 7 of 120 runs (N51, window
  writes) and 1 of 32 (Y46, pixmap writes), all on Chrome and the text editor, 15 to 25 patches in
  one frame. Main control: not applicable (no fills). The noise design fails its safety rule.
- Grid + edges (G51) hit the cap in 90 of 120 runs: edge patches sat in the GTK shadow border.
  Fix written (inset by `_GTK_FRAME_EXTENTS`), not yet measured.

## Resumed 20:05 (owner answers), chain3; STOPPED 2026-12-22 00:19: private Shell crashed

- Owner: the live crash is the known BadWindow/SendEvent Mutter crash (also Nov 23 and Dec 18); no
  cause is claimed here. Our X tools refuse every display but the private one. Leftover private
  Shell 138393 and xready 138866 stopped by exact pid. Live Shell is now 255389; isolation OK.
- New live line 19:43:46 `g_hash_table_steal_extended: assertion 'hash_table != NULL'` from pid
  255389, 47 s after its start, before any of my work resumed; journal mark moved to 20:05.
- Edge fix (frame-extents inset), G81-82, 20 runs each: eog 0 caps, editor-warm 0, editor-reset 2.
- Phase 1 done (40 per cell, calculator 80): see findings. Cap tiers stopped in cell
  S91-ffplay-black (cap 10000) run 1: the PRIVATE Shell 1310574 logged
  `meta_window_get_work_area_for_monitor: assertion 'which_monitor >= 0' failed` at 00:18:57 and
  was gone at 00:19:07 ("CRASH: gnome-shell or boot id changed before run 2"). Live Shell 255389
  unaffected; isolation OK after. Stopped to ask the owner.

## Batches (chain2, started 18:00, stopped after round 51 + M52)

Phase 1 main / grid+edges / noise on 12 cells x 40; calculator 80; phase 2 caps 1000 to 10000 on
the cells with caps and the synthetic slow windows; phase 3 one core.
