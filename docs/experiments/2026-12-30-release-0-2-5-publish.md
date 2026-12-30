# spawn-at 0.2.5: merge and release run

Queue item `spawn-at-release-025`, attempt 1. 2026-12-30, started 20:16 IST.

**State when this text was merged: tests passed, ready to merge and tag.** The results of the merge,
the tag and the published files come after it, in a follow-up pull request from the branch
`spawn-at-release-025`.

The owner asked for this release on 2026-12-30 at 20:10 IST: "release 0.25". The run takes draft
pull request #117 (prepared on 2026-12-26, see
[the earlier record](2026-12-26-release-0-2-5.md)), tests it, merges it, tags `v0.2.5` and checks
what was published. Nothing is installed on either laptop.

## Machine and tools

| Item | Value |
| :-- | :-- |
| Laptop | `harsh-patel-asus-vivobook` (old) |
| CPU | Intel Core i7-10510U, 4 cores, 8 threads |
| RAM | 7.1 GiB |
| OS | Ubuntu 26.04.1 LTS, kernel 7.0.0-56-generic |
| GNOME | Shell 50.1, Wayland |
| Tools | rustc 1.99.1, cargo 1.99.1, node v22.22.1 (tests), node v24.22.0 (docs site), npm 9.2.0 (system), git 2.53.0, gh 2.108.0 |
| Model | Claude Sonnet 5.6 |

## Repository

| Item | Value |
| :-- | :-- |
| Repository | `harshp2008/spawn-at` |
| Worktree | `../spawn-at-release-025-wt` |
| Branch | `spawn-at-release-025`, pushed to the branch of #117 (`spawn-at-release-crashfix`) as a fast-forward |
| Base | `main` `b6dd398` (not moved since #117 was opened, so no rebase) |
| Head of #117 at the start | `d121bcd`, checks `check`, `check-other-os`, `docs` passed |

## Counts at `1c5955c`

Raw output is in `docs/evidence/release-0-2-5-publish/data/`.

| Check | Result |
| :-- | :-- |
| Rust tests | 1411 passed, 0 failed, 5 ignored (`spawn-at` 559, `spawn-at-core` 64, `xtask` 149, `spawn-at-verify` 639) |
| Node tests | 305 of 305 |
| `fmt`, clippy `-D warnings`, `docs-check-src` | exit 0 |
| `check-release-version v0.2.5`, `check-release-notes v0.2.5` | passed; all 8 versions are 0.2.5 |
| `cargo build --release --locked` | exit 0, 103 s; prints `DEV BUILD 0.2.5` (no tag here yet) |
| Checks of #117 (`check`, `check-other-os`, `docs`) | passed |
| `release.yml` dry run 52773832730, tag input `v0.2.5` | success; "Publish the release" skipped |

The counts are the same as the 2026-12-26 run.

## Choices

| Choice | Why | Undo |
| :-- | :-- | :-- |
| Release date changed from 26 to 30 Dec in the changelog, release notes and docs site | #117 asked for it when tagging on another day | revert the commit `1c5955c` |
| Commits pushed to #117's own branch, no new PR for the release | the item says to merge #117 | revert the commits |
| No GNOME Shell started, no rig run | `assets/` is the same tree (`43aa29e`) as the one the counts were measured with | run the rig of `x11-blank-frame-07` |

## Done / To do / Bugs

Done
- Checked there is no `v0.2.5` tag (local or on GitHub) and no `v0.2.5` release. Newest was v0.2.4.
- Changed the release date, ran the test gate and the dry run.

To do (at the time of the merge)
- Merge #117, tag `v0.2.5`, check the published files.

Bugs
- None found by this run.
