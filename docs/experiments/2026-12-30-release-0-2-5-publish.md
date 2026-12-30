# spawn-at 0.2.5: merge and release run

Queue item `spawn-at-release-025`, attempt 1. 2026-12-30, started 20:16 IST.

**State: in progress.** The merge into `main` and the tag `v0.2.5` have not happened yet.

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

## Done / To do / Bugs

Done
- Checked there is no `v0.2.5` tag (local or on GitHub) and no `v0.2.5` release. Newest is v0.2.4.
- Checked that `assets/` here is the same git tree (`43aa29e`) as at `7fa5464`, the commit the
  crash counts were measured with.

To do
- Change the release date to 2026-12-30.
- Run the test gate and a `release.yml` dry run.
- Merge #117, tag, check the published files.

Bugs
- None found by this run so far.
