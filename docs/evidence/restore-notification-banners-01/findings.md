# Are the filmed flash-test results published?

No, not on 2026-12-31 at 11:13 IST. Notification banners stay off.

## The run

- Date: 2026-12-31. Start 11:11 IST. The checks and this page were done by 11:15 IST.
- Laptop (old): harsh-patel-asus-vivobook, Intel i7-10510U, 8 threads, 7.1 GiB RAM, Ubuntu 26.04.1,
  kernel 7.0.0-56-generic, GNOME Shell 50.1.
- Repo harshp2008/spawn-at. Branch `restore-notification-banners`, from `main` at `963d4f0`. The head
  is the commit that holds this page.
- Tools: git 2.53.0, gh 2.108.0.

## What was seen (all MEASURED)

`gsettings get org.gnome.desktop.notifications show-banners` read `false`.

`git ls-remote origin refs/heads/main` gave `963d4f0`. On that commit,
`git ls-tree -r --name-only origin/main docs/evidence | grep -ci flash-truth` gave `0`.

The latest release is v0.2.5, published 2026-12-30 15:04 UTC. That is before the filmed session began
(31 December, 01:26 IST), so it cannot hold its results.

| Pull request | What it holds | State | Base | Merge state with its base | Checks |
| :-- | :-- | :-- | :-- | :-- | :-- |
| #118 | the camera rig | open draft | `main` | conflicts | 3 passed, 2 skipped |
| #124 | first filmed session | open draft | #118's branch | mergeable | 2 failed, 1 passed, 2 skipped |
| #125 | missed plants, final counts | open draft | #124's branch | mergeable | 3 passed, 2 skipped |
| #126 | pause page with a summary of the camera results | open draft | `main` | clean | 3 passed, 2 skipped |

#118 conflicts with `main` in four files: `CHANGELOG.md`, `docs-site/astro.config.mjs`,
`docs-site/src/content/docs/experiments/index.md` and `docs/TEST_LOG.md`.

## What is still unpublished

- The record of the first filmed session, `docs/evidence/flash-truth-session-01/` (#124).
- The record with the final counts, `docs/evidence/flash-truth-missed-plants-01/` (#125).
- TEST_LOG 6.64 and 6.65 and their website pages (#124 and #125).
- The camera rig those results were measured with (#118).
- The summary of the results in `docs/PAUSED.md` and the findings page (#126).

## To publish them

GUESS (order taken from how the pull requests are stacked, not tried): solve #118's conflicts and
merge it, point #124 at `main` and merge it, then #125, then #126. Project rules do not let Claude
merge. After that, this turns banners back on:

    gsettings set org.gnome.desktop.notifications show-banners true

The same command works now if you want banners before publishing.

## Choices

- Banners left at `false`, because the condition was not met. Nothing to undo.
- A draft pull request on `main` counted as not published, because the request names `main`, a
  release, or docs on `main`. To overrule: run the command above.
- The first session turned banners on at 04:17 IST, after pushing to a draft (READ: its report). The
  later filming round ran with them off (READ: the report of `flash-truth-missed-plants`). This run
  did not change either.
- A record and a draft pull request were still made, because every queue run must leave one. Undo:
  close the pull request and delete the branch `restore-notification-banners`.
- No TEST_LOG entry or website page: nothing about spawn-at was measured, and #118, #124 and #125
  already add TEST_LOG entries. Undo: add the entry.
- README and CHANGELOG not changed: nothing a user would notice changed. The pause note for the
  README is already in #126.

## Corrections

None.

## Not run

- No tests, build or docs-site build on the laptop (documents only; CI runs on the pull request).
- No filming, no GNOME Shell session, no install.

## Not sure

- Whether #124's two failed checks matter once #125 is on top. Their logs were not read.

## Done / To do / Bugs

- Done: checked publication; left the setting alone; wrote this record.
- To do: publish #118, #124, #125, #126; then turn banners on.
- Bugs: none found in this run.

## Tracker entry

2026-12-31 spawn-at: filmed flash results not published (#118, #124, #125, #126 still drafts).
Notification banners left off on the old laptop.
