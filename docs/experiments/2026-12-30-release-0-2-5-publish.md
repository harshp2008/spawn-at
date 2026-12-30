# spawn-at 0.2.5: merge and release run

Queue item `spawn-at-release-025`, attempt 1. 2026-12-30, started 20:16 IST, ended about 20:45 IST.

**State: released.** v0.2.5 was published at 20:34 IST (15:04 UTC) and is the latest release:
<https://github.com/harshp2008/spawn-at/releases/tag/v0.2.5>. It was not installed on either laptop.

The owner asked for this release on 2026-12-30 at 20:10 IST: "release 0.25". The run took draft
pull request #117 (prepared on 2026-12-26, see
[the earlier record](2026-12-26-release-0-2-5.md)), tested it, merged it, tagged `v0.2.5` and
checked what was published.

## Install it (each laptop)

```bash
curl -fsSL https://raw.githubusercontent.com/harshp2008/spawn-at/main/install.sh | bash -s -- --version v0.2.5
```

Accept "upgrade in place" if it asks. Then save your work, log out and log back in. Until the log-out
the Shell keeps running the old extension, with the crash in it.

Do not use `spawn-at update` on these two laptops. Both run a development build (`DEV BUILD 0.2.4`,
previous commit `777867c-dirty`), and a development build cannot check for updates. MEASURED with
`spawn-at -V`: the old laptop today, the main laptop on 2026-12-26.

## Go back to 0.2.4 (each laptop)

```bash
curl -fsSL https://raw.githubusercontent.com/harshp2008/spawn-at/main/install.sh | bash -s -- --version v0.2.4
```

**The installer asks what to do, and its default keeps 0.2.5. Choose "Downgrade in place".** Then log
out and back in. READ from `src/platform/upgrade.rs` at `v0.2.4`; not run. MEASURED up to the
installer launch: 0.2.4 downloads, with a warning that the release has no `SHA256SUMS`.

This gives the released 0.2.4, not the development build the laptops have now. 0.2.4 has neither
crash fix.

## Revert the release

| What | How |
| :-- | :-- |
| Make `install.sh` and `update` pick 0.2.4 again | `gh release edit v0.2.4 --latest` (not tried) |
| The code on `main` | a pull request with `git revert -m 1 adc23bc` |
| The tag | stays: a repository rule forbids deleting or moving `v*` tags |

## Machine and tools

| Item | Value |
| :-- | :-- |
| Laptop | `harsh-patel-asus-vivobook` (old) |
| CPU | Intel Core i7-10510U, 4 cores, 8 threads |
| RAM | 7.1 GiB |
| OS | Ubuntu 26.04.1 LTS, kernel 7.0.0-56-generic |
| GNOME | Shell 50.1, Wayland |
| Tools | rustc 1.99.1, cargo 1.99.1, node v22.22.1, npm 9.2.0, git 2.53.0, gh 2.108.0 |
| Model | Claude Sonnet 5.6 |
| Load | 1 minute load 0.5 to 1.4 where read. No timing was measured. |

## Repository

| Item | Value |
| :-- | :-- |
| Repository | `harshp2008/spawn-at` |
| Worktree | `../spawn-at-release-025-wt` |
| Branch | `spawn-at-release-025` |
| Base | `main` `b6dd398` (not moved since #117 was opened, so no rebase) |
| Head of #117 at the start | `d121bcd`, checks passed |
| Head of #117 as merged | `ecafe94` |
| Merge commit, tagged `v0.2.5` | `adc23bc` (same file tree as `ecafe94`) |

## Counts

Raw output is in `docs/evidence/release-0-2-5-publish/data/`.

| Check | Result |
| :-- | :-- |
| Rust tests at `1c5955c` | 1411 passed, 0 failed, 5 ignored (`spawn-at` 559, `spawn-at-core` 64, `xtask` 149, `spawn-at-verify` 639) |
| Node tests | 305 of 305 |
| `fmt`, clippy `-D warnings`, `docs-check-src` | exit 0 |
| `check-release-version v0.2.5`, `check-release-notes v0.2.5` | passed; all 8 versions are 0.2.5 |
| `release.yml` dry run 52773832730 | success, publish step skipped |
| Checks of #117 at `ecafe94`, then CI and Docs on `main` at `adc23bc` | passed |
| `release.yml` run 52776104754 (tag push) | success, release published |
| Published archive against `SHA256SUMS` | OK |
| Published binary | prints `spawn-at 0.2.5`; contains the closed-window check |
| `install.sh` from `main` with no version | picks `v0.2.5` |
| `install.sh --version v0.2.5` | checksum verified, stopped on purpose before installing |
| Docs site | the 0.2.5 release notes page answers 200 with the date 2026-12-30 |

The test counts are the same as in the 2026-12-26 run. Only documents differ between `1c5955c` and
`ecafe94`.

## Bugs

| Bug | State |
| :-- | :-- |
| A closed hidden window crashes GNOME Shell (up to 0.2.4) | **fixed, released in 0.2.5**; not yet installed on the laptops |
| The rollback instruction did not say that 0.2.4's installer keeps 0.2.5 by default | found by this run; instruction fixed in the release notes and `CHANGELOG.md`. The text of the GitHub release page was made before and does not say it. Update 2026-12-30, 21:41 IST: the page says it now ([merge run](2026-12-30-merge-121-docs.md)) |
| A window that closes during placement ends with "did not appear within 2s" | open, known from #114 |

## Choices

| Choice | Why | Undo |
| :-- | :-- | :-- |
| Release date changed from 26 to 30 Dec | #117 asked for it when tagging on another day | revert `1c5955c` |
| Commits pushed to #117's own branch | the item says to merge #117 | revert the commits |
| Annotated tag made on the merge commit by its id, without switching the main checkout | the run rules forbid switching it | none needed |
| No GNOME Shell started, no rig run | `assets/` is the same tree (`43aa29e`) as the one the crash counts were measured with | run the rig of `x11-blank-frame-07` |
| The GitHub release page text left as the workflow wrote it | it is the documented process; the command in it is right | `gh release edit v0.2.5 --notes-file <file>` to add the downgrade line. Update 2026-12-30: added by the [merge run](2026-12-30-merge-121-docs.md) |

## Done / To do

Done
- Checked there was no `v0.2.5` tag or release.
- Changed the date, ran the test gate and the dry run.
- Marked #117 ready, merged it, tagged `v0.2.5`, checked the release and the site.

To do (owner)
- Install on each laptop and log out.
- Merge the draft pull request with this record (documents only). Update 2026-12-30: done, #121 was
  merged at 21:40 IST as `963d4f0`.

## Not run

- An install, an upgrade, a downgrade or a log-out, on any laptop.
- A GNOME Shell of any kind. The crash was not reproduced or re-tested.
- `gh release edit v0.2.4 --latest`.
- The legacy extension (GNOME 42 to 44), Xorg, other GNOME versions, macOS, Windows.

## Checklist

- [x] findings.md and README.md in `docs/evidence/release-0-2-5-publish/`
- [x] row added to `docs/evidence/INDEX.md`
- [x] new facts added to `docs/KNOWLEDGE.md`
- [x] `CHANGELOG.md` updated
- [x] entry added to `docs/TEST_LOG.md` (6.61) and its site page
- [x] corrections made where earlier statements were wrong
- [x] "not run" and "not sure" lists written (in `findings.md`)

## Tracker entry

2026-12-30: spawn-at 0.2.5 released (tag `v0.2.5` on `adc23bc`, GNOME crash fix). Not installed yet
on either laptop. Owner: run the install line above on each, then log out and in.
