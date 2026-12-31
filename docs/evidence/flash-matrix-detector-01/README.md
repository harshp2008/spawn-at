# FLASH-MATRIX-DETECTOR-01

What this run is: a phone camera films spawn-at opening windows of many toolkits and apps (Qt 5,
Qt 6, GTK 3, GTK 4, Tauri, Electron, Chrome, VS Code, Calculator, Firefox, Nautilus, a terminal),
on native Wayland and XWayland, on the old laptop (GNOME 50.1). The same launches are checked by
the built-in flash watch, and the two are compared launch by launch. It also judges the saved clips
of the earlier camera runs again, under Harsh's rule that a full-size window appearing at its own
place is an opening.

How to read it:

- `findings.md`: the story and the numbers, part by part.
- `../../experiments/2026-12-31-flash-matrix-detector-01.md`: the run record (machine, times,
  running list, every choice and how to undo it, bugs, tracker entry).
- `data/rejudge/`: the saved clips judged again with `94ff710` (verdicts as JSON lines and the
  text the tool printed; `flagged-frames-94ff710.tsv` lists every flagged or opening frame).

The clips themselves are too big for the repository; where they are kept is in `findings.md`.
