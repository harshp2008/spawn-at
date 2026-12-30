# Blank frame record and a recheck of the open pull requests (2026-12-21)

About 00:13 to 00:45 IST. Model Claude Sonnet 5.5. Nothing was merged, tagged or installed. No new
measurement run was made: no private Shell was started for this work.

This repo keeps measured runs in `docs/evidence/`. This page is here because the owner asked for it, and
it points at those folders.

## 1. X11 blank frames: recorded, no fix

The success rule was not met, so there is no fix pull request. Runs with a blank frame, of 40 each
(MEASURED, `docs/evidence/x11-blank-frame-01/data/runs-compare.csv`):

| App | `main` | With the pixel check |
| :-- | --: | --: |
| Text editor, saved size deleted | 19 | 1 |
| Text editor, one already open | 4 | 0 |
| Calculator | 15 | 0 |
| Qt Assistant (Qt 5) | 24 | 0 |
| Chrome, first start | 29 | 7 |
| Chrome, already running | 19 | 0 |
| All | 110 of 240 | 8 of 240 |

Correction (2026-12-21, later): the two Chrome rows are not reliable, because a keyring password
dialog dimmed the private screen in those runs. See `docs/evidence/x11-blank-frame-02/`, where Chrome
was measured again.

Corrected: the freeze of about 0.96 s was not a single case. 2 runs froze the private Shell for more
than half a second (561 and 959 ms).

The owner said the 4 journal lines at 23:21 to 23:22 on 2026-12-20 were neither from this run nor from
the orchestrating session. They were treated as unrelated and not looked into.

A fixed 60 ms wait was not tried live. The owner is deciding that.

## 2. Qt size fix (#104)

The runs were made on 2026-12-20, before this session. They were checked again here, not repeated.

- Chrome with the fix: 10 of 10 right, and 20 of 20 in the back-to-back batches (20 of 20 with the old
  code). Median time to show, back to back: 29.2 ms old, 28.25 ms new (`runs.csv`).
- Qt, growing from 700x500: wrong in 32 of 90 before and 0 of 90 with the fix (`runs.csv`).
- The extension file the Chrome runs loaded was last changed at 12:57 and the runs started at 16:19 or
  later, so they ran the committed code. The cells hold no file hashes.
- Rerun now on `45ad853`: fmt and clippy clean; Rust 529, 64, 148 and 639 pass, 5 ignored; node 315 of
  315 pass; docs site builds.
- Added a note to TEST_LOG 6.48 that the `stack_position` assertion is chronic and treated as unrelated.

## 3. Recheck of #102, #103 and #104

Numbers in their text were compared with their data files.

| Pull request | Numbers | Changed |
| :-- | :-- | :-- |
| #102 | match | dated note: a sampler that only reads `/proc` has run since 2026-12-20 11:29, so "nothing is measuring" was out of date; added the end date to "32 of 32 days" |
| #103 | match | dated pointer: the Qt bug it calls "cause not known" now has a fix in #104 |
| #104 | match | the note above |

All four branches, merged one after another onto `main` `9aa9458` in a throwaway trial, had no conflict.
The test log then runs 6.42 to 6.49 with no number used twice, and `KNOWLEDGE.md` has 226 lines of 300.

## Pull requests (all drafts)

- https://github.com/harshp2008/spawn-at/pull/102
- https://github.com/harshp2008/spawn-at/pull/103
- https://github.com/harshp2008/spawn-at/pull/104
- https://github.com/harshp2008/spawn-at/pull/105

Before this page was added, all four passed CI and GitHub called all four mergeable.

## Blocked by the safety hook

`dcg` refused two commands because it could not check them. Neither was reworded to get past it.

- An inline script that edited #102's files. The edits were made with the Edit tool.
- A shell loop that read pull request states. One `gh pr list` call was used.

## Not done

- No new Chrome or Qt runs, and no test of the 60 ms wait.
- Local Rust and node tests on the #102 and #103 branches. They change documents only; CI ran them.
