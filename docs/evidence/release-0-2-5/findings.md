# What we found preparing 0.2.5

## In one place

Update, 2026-12-30: the owner asked for the release, and run `spawn-at-release-025` took this branch
on. Its record is `docs/experiments/2026-12-30-release-0-2-5-publish.md`. The text below is as it
stood on 2026-12-26.

0.2.5 is built and tested on a branch. It is not released. The command that would have merged the
crash fix into `main` was refused by the permission check of the session, so nothing reached `main`,
no tag was made and nothing was published. People still get 0.2.4, which has the crash.

## The crash fix

READ. I read the diff of #114. Every step of a placement, and every wait inside a step, checks that
the window is still there before the window is moved, focused or shown.

MEASURED (`data/tests-node.txt`, `data/tests-node-old-extension.txt`). With the fix 305 of 305 node
tests pass. With the new tests and the extension of `main`, 9 fail: 8 new tests and 1 changed one.

NOT MEASURED HERE. The crash counts (33 of 40 before, 0 of 40 after) were measured on OLD-LAPTOP in
the run `x11-blank-frame-07` (pull request #115). This run did not repeat them.

Correction of what is often said about those counts, from that run's `data/runs.csv`:

- The 33 of 40 is `main` at `b6dd398`. That commit is not a release. It is 0.2.4 plus the texture gate
  and the leak fix.
- The 0.2.4 tag itself was run 30 times, all with the laptop idle, with 0 crashes. It was never run
  on a busy laptop.
- READ: the 0.2.4 extension has no closed-window check and moves the window after its wait, so the
  same path is there. That 0.2.4 itself can crash is an inference from the code, not a measurement.

## The release build

MEASURED, on the branch at `fab3d23`:

| Check | Result |
| :-- | :-- |
| `cargo fmt --check`, clippy with `-D warnings` | clean |
| Tests of `spawn-at`, `spawn-at-core`, `xtask` | 559, 64 and 149 passed |
| Tests of `spawn-at-verify` | 639 passed, 5 ignored |
| Rust total | 1411 passed, 0 failed, 5 ignored |
| `node --test tests/*.js` | 305 of 305 |
| `cargo xtask docs-site` | exit 0, no broken internal link |
| Tag build in a throwaway repository (`data/rehearsal.txt`) | 559 passed; the binary prints `spawn-at 0.2.5` |
| `install.sh` against the built files, stand-in `curl` | checksum verified, then stopped on purpose before installing |
| Dry run of `release.yml` on GitHub, run 51861812388, tag input `v0.2.5` | success; "Publish the release" skipped |

After the dry run the newest release was still v0.2.4 and there was no `v0.2.5` tag.

## The other pull requests

| PR | Verdict | Why |
| :-- | :-- | :-- |
| #112, X11 marker | not ready | It conflicts with #114 in `assets/gnome/modern/extension.js` (MEASURED, `git merge-tree`). The two were never run together. Its Qt layout fault is open (50 of 160 and 34 of 160 quiet runs, its own numbers). It was never run on a real screen. It is off by default. |
| #111, records 6.55 | not merged | It conflicts with `main` in `docs-site/astro.config.mjs`, `experiments/index.md` and `docs/KNOWLEDGE.md`. It is labelled docs only, but it also adds the `wait.x11_settle_ms` code: 15 files outside `docs/` and `docs-site/` differ from its merge base. |
| #115, records 6.56 | not merged | Stacked on #111, so it cannot go in without it. |
| #113 | left out | As told: still being built. |

## Found on the way

- A changelog entry under Unreleased said "no new log-in is needed for this release". That is wrong
  for 0.2.5, because the extension files change. Corrected in place.
- The binary on this laptop is a development build (`DEV BUILD 0.2.4`, commit `777867c-dirty`), so
  the install step uses `install.sh`, not `spawn-at update`.

## Not run

- The published files of 0.2.5 (there are none), and `install.sh` picking v0.2.5 from GitHub.
- A GNOME Shell of any kind, private or live. The crash was not reproduced or re-tested here.
- An install, an upgrade from 0.2.4, a log-out.
- The legacy extension (GNOME 42 to 44), Xorg, other GNOME versions, macOS, Windows.

## Not sure

- Whether GNOME Shell 46 (this laptop) has the same abort as 50.1. It was not tested.
- How often release 0.2.4 itself crashes on a busy laptop. It was not measured.

## Corrections

- **2026-12-26.** `CHANGELOG.md`, the startup id entry: the sentence about no new log-in was wrong
  for this release. Corrected there with a dated line.
- **2026-12-26.** The changelog entry and README row from #114 called the 33 of 40 the "released
  extension" and "v0.2.4". The build was `main` at `b6dd398`, not a release. Corrected in
  `CHANGELOG.md` (dated line), the README, the release notes and the shortcomings page. #114's own
  text still says "Released `main`".
