# DOCS-DATES-01: findings

Labels: **MEASURED** = run here, output in `data/`. **READ** = read in the code. **GUESS** = not checked.

## Verdict

Every page of the docs site now shows when it was created and when it was last updated. Both dates come
from git. On the built site, 113 of 113 pages show the same dates as git (MEASURED,
`data/pages-against-git.txt`). The 114th is the "page not found" page, which has no file and no dates.

"Last updated" means the file changed. It does not mean that anyone checked its facts again.

## How the site is built (READ)

- The site is Starlight 0.42.6 on Astro 7.4.0. `cargo xtask docs-site` builds it.
- `docs-mirror` copies 14 files of `docs/` and the release notes into the site before the build. The
  copies are not in git, so git has no dates for them.
- Starlight has a "last updated" setting. It works for files in git and shows nothing for the copies.
- Only `docs.yml` builds or deploys the site. `ci.yml` and `release.yml` do not.
- `docs.yml` used the default checkout, which fetches one commit.

## What was built

1. `cargo xtask docs-dates` writes `docs-site/src/generated/page-dates.json`. It holds the day each page
   was added, following renames. For a copied page it uses the file in `docs/`, and adds the day that
   file last changed.
2. Starlight's own setting gives "Last updated" for all other pages.
3. One small component, `PageDates.astro`, prints both dates at the foot of the page.
4. `docs.yml` fetches the full history. It also passes `--require-full-history`, which stops the build
   if the history is missing.

## Clones without the full history (MEASURED, `data/shallow-clone.txt`)

In such a clone git says that every file was added by the newest commit. `install.md` would say
2026-12-20 instead of 2026-10-24. So the step writes no dates there, and the pages show none: 0 of 91
pages had a date. With `--require-full-history` the step fails and says what to change.

## Tests (MEASURED, `data/checks.txt`)

| Check | Result |
| :-- | :-- |
| `cargo test --locked -p spawn-at` | 529 pass, 0 fail |
| `cargo test --locked -p spawn-at-core` | 64 pass, 0 fail |
| `cargo test --locked -p xtask` | 148 pass, 0 fail (141 on `main`; 7 new) |
| `node --test tests/*.js` | 261 pass, 0 fail (no change) |
| `cargo fmt --check`, `cargo clippy` (whole workspace, the features CI uses) | clean |
| `cargo xtask docs-site --require-full-history` | passes |

## Bugs found on the way

- The new tests start git, and that made an older test of `docs_cli` fail once with "Text file busy". The
  older test writes a small program and runs it, and a process started at the same moment can keep that
  file open. Both groups of tests now share one lock. After that, 30 of 30 repeated runs passed.
- Tests that make a temporary git repository could have written to the real one when started from a git
  hook, because a hook sets `GIT_DIR`. The code now removes that variable. Found by reading, not by a
  failure.

## Choices that can be undone

- **CLI reference pages.** They are made from the `--help` text, which lives in six source files. All
  of them show the oldest and newest date of those six files. So "Created" on the page of a newer
  command is earlier than the command itself.
- **Plain days.** Dates are UTC days, written as 2026-10-16.
- **The place of entry 6.44 in the test log.** It is near the top, so that this pull request and the
  one for the leak fix do not conflict.

## Corrections

None.

## Not sure

- Git follows renames by looking at how similar two files are. A new page that starts as a copy of an old
  one could get the date of the old page. This happened to no page of the site today. `docs/TEST_LOG.md`,
  which is not on the site, is an example: git gives the date of the file it was split from.

## Not run

- The deploy to GitHub Pages. It runs only after a merge to `main`.
- `cargo test -p spawn-at-verify`. This change does not touch that crate, and CI runs its tests.
- Browsers other than headless Chrome. One page was looked at, at 1280 and 390 pixels wide.

## How to undo

After a merge: `git revert b920552 8dbd957 2732609 dfd3744`.
