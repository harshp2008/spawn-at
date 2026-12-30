# What we found releasing 0.2.5

## In one place

0.2.5 is released. `install.sh` with no version now installs it. Neither laptop has it yet. Each one
needs the install command and then a log-out.

## The release

MEASURED (`data/tests-main-crates.txt`, `data/tests-verify.txt`, `data/tests-node.txt`). Before the
merge, 1411 Rust tests passed with 0 failed and 5 ignored, and 305 of 305 node tests passed.

MEASURED (`data/release-published.txt`). The tag push ran every step of `release.yml` and published
the archive and `SHA256SUMS`.

MEASURED (`data/verify-published.txt`). The downloaded archive matches its checksum. The binary
prints `spawn-at 0.2.5`, not a development build. It holds the names `_batchWindowClosed` and
`BATCH_WINDOW_CLOSED` from the crash fix.

## Going back to 0.2.4

READ (`src/platform/upgrade.rs` at `v0.2.4`). Installing 0.2.4 over 0.2.5 is a downgrade to the
installer. In a terminal it asks, and the default keeps 0.2.5. You must choose "Downgrade in place".
The instructions written on 2026-12-26 did not say this.

MEASURED (`data/verify-published.txt`). `install.sh --version v0.2.4` downloads and starts the
installer. It warns that 0.2.4 has no checksum file.

## Not run

- An install, an upgrade, a downgrade or a log-out. So the downgrade question was read, not seen.
- A GNOME Shell. The crash counts come from `x11-blank-frame-07` (pull request #115) and apply
  because the extension files are the same tree.
- `gh release edit v0.2.4 --latest`.
- The legacy extension, Xorg, other GNOME versions, macOS, Windows.

## Not sure

- How 0.2.5 behaves in a live login session. It has not been run in one.
- Whether the development build on the laptops is read as older than 0.2.5 or as unknown. In both
  cases the installer's default is "upgrade in place" (READ).

## Corrections

- **2026-12-30.** `CHANGELOG.md` and `docs/release-notes/0.2.5.md` gave the command to go back without
  saying that the installer's default keeps 0.2.5. Added there with a dated line.
