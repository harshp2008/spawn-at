# release-0-2-5-publish: merging, tagging and publishing 0.2.5

Read `findings.md` first. The full run record is
`docs/experiments/2026-12-30-release-0-2-5-publish.md`.

| Item | Value |
| :-- | :-- |
| When | 2026-12-30, from 20:16 IST |
| Model | Claude Sonnet 5.6, unattended queue run `spawn-at-release-025` |
| Branch | `spawn-at-release-025`; merged through pull request #117 as `adc23bc` |
| Machine | `harsh-patel-asus-vivobook`: Intel Core i7-10510U, 8 threads, 7.1 GiB RAM |
| System | Ubuntu 26.04.1, GNOME Shell 50.1 (Wayland), kernel 7.0.0-56-generic |
| Tools | rustc 1.99.1, cargo 1.99.1, node v22.22.1, git 2.53.0, gh 2.108.0 |

Nothing was installed over this machine's spawn-at binary or extension. No GNOME Shell was started.

| File | What it holds |
| :-- | :-- |
| `findings.md` | what was checked, what was found, what was not done |
| `data/gate-steps.txt` | each step of the test gate with its exit status and time |
| `data/tests-main-crates.txt` | test result lines of `spawn-at`, `spawn-at-core`, `xtask` |
| `data/tests-verify.txt` | test result lines of `spawn-at-verify` |
| `data/tests-node.txt` | node test totals |
| `data/release-dry-run.txt` | the steps of the `release.yml` dry run |
| `data/release-published.txt` | the steps of the publishing run and the release's files |
| `data/verify-published.sh.txt` | the script that checked the published files |
| `data/verify-published.txt` | its output |
