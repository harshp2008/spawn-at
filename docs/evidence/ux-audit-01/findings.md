# ux-audit-01: what a user sees

Date: 2026-12-24, 13:15 to about 14:00 IST for this part. Machine: HP Laptop 15-fd1xxx (hostname
harsh), Intel Core Ultra 7 155H, 22 threads, 24 GB RAM, Ubuntu 24.04.5, GNOME Shell 46.0, kernel
7.0.0-56-generic. Branch `docs/ux-audit-2026-12-24` from `main` `9aa9458`. Another long run was
active on the machine; nothing here is a timing figure.

## What was done (MEASURED)

- Release build of `main`; every subcommand's `--help`; wrong input, unknown words, bad config,
  blocked network, no session, a private bus with no Shell, `NO_COLOR`, 60 columns.
- Docs site built (checks passed: no broken internal link) and screenshotted at 1280 and 360 px.
- No test suite was run: no code changed. Test counts: 0 run.

## Result

4 broken, 6 confusing, 3 ugly, 7 polish. The full list with fixes is in
`docs/ux-audit-2026-12-24.md`. New findings that are not in the issue list: `query` answering
`0, 0` or an empty table with status 0, `--channel nightly` accepted by `update`, the silent X11
fallback wording, internal markup in `--help`, and the placeholder pictures.

Known already: #52 and #54 (both addressed by draft PR #109, not merged).

## Not sure

- What C2 looks like with a real Shell and no extension (not run).
- What `--version` prints on a release build (not run).

## Not run

A real GNOME or X11 session, `install`, `uninstall`, `install.sh`, the TUI, GNOME 42 to 44 and 50.

## Choices and how to undo them

- Docs only, no fixes: the item asked for an audit. Undo: close the pull request and delete the branch.
- No CHANGELOG entry: a user would not notice this change.
- Test log number 6.46: 6.45 is taken on `docs/post-merge-cleanup` (open PR #102).
