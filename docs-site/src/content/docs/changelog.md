---
title: "Changelog"
---

The changelog is `CHANGELOG.md` in the repository. It follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and
[Semantic Versioning](https://semver.org/). New entries go under "Unreleased" until a tag is made.

**[Read CHANGELOG.md on GitHub](https://github.com/harshp2008/spawn-at/blob/main/CHANGELOG.md)**

Every release also has a page of plain-language notes. They are in the
[Release notes](/spawn-at/release-notes/) section of the menu.

## Releases listed in it

| Version | Date | Release notes |
| :--- | :--- | :--- |
| 0.2.6 | 2026-12-31 | [Notes](/spawn-at/release-notes/0-2-6/): VS Code opens where you asked on GNOME 50 Wayland (it was placed for a stale minimum size), and GNOME 50 no longer logs the unmaximize argument warning; log out and back in after upgrading; see the changelog in the repository |
| 0.2.5 | 2026-12-30 | [Notes](/spawn-at/release-notes/0-2-5/): fixes two GNOME Shell crashes (a window that closes while hidden, and closing a focused GTK4 window on XWayland); CLI and updater fixes (#52, #53, #54, #61, #62, #91, #92), the X11 texture gate and the window-record leak fix in the extension; log out and back in after upgrading; see the changelog in the repository |
| 0.2.4 | 2026-10-21 | [Notes](/spawn-at/release-notes/0-2-4/): A headless update that changes the extension on Wayland now notifies once and leaves a marker that `spawn` reads (#87); the install notice is driven by a list of tested environments and GNOME 50.1 is listed as partly tested; `-V` on a dev build shows the crate version; a clear message when a menu has no terminal; a plain note for the first-install `enable` exit 2; the release workflow checks the tag against every crate version and has a dry run (#88); see the changelog in the repository |
| 0.2.3 | 2026-10-21 | [Notes](/spawn-at/release-notes/0-2-3/): A spawn that no window claims no longer misplaces the next window of the app (#84, #85); needs the new CLI and the protocol-7 extension; see the changelog in the repository |
| 0.2.2 | 2026-10-21 | [Notes](/spawn-at/release-notes/0-2-2/): GNOME Shell 49 and 50 listed in the extension metadata, clearer extension diagnostics and placement log line (#82); see the changelog in the repository |
| 0.2.1 | 2026-10-18 | [Notes](https://github.com/harshp2008/spawn-at/blob/main/docs/release-notes/0.2.1.md): fixes for #47, #48, #49, #50, #51, #56, #57 and #58; the GNOME extension is unchanged |
| 0.2.0 | 2026-10-18 | [Notes](https://github.com/harshp2008/spawn-at/blob/main/docs/release-notes/0.2.0.md): the same code as 0.2.0-beta.6; documentation and version only |
| 0.2.0-beta.6 | 2026-10-17 | [Notes](https://github.com/harshp2008/spawn-at/blob/main/docs/release-notes/0.2.0-beta.6.md): the installer's PATH advice is idempotent and mentions logging out; otherwise docs and tests |
| 0.2.0-beta.5 | 2026-10-17 | [Notes](https://github.com/harshp2008/spawn-at/blob/main/docs/release-notes/0.2.0-beta.5.md): unsupported-desktop refusal, `install.sh` prompt, docs site, Known limits; developer-tool changes |
| 0.2.0-beta.4 | 2026-10-15 | [Notes](https://github.com/harshp2008/spawn-at/blob/main/docs/release-notes/0.2.0-beta.4.md): code restructured for other platforms; experimental Sway backend |
| 0.2.0-beta.3 | 2026-10-15 | [Notes](https://github.com/harshp2008/spawn-at/blob/main/docs/release-notes/0.2.0-beta.3.md): the install flow |
| 0.2.0-beta.2 | 2026-10-14 | [Notes](https://github.com/harshp2008/spawn-at/blob/main/docs/release-notes/0.2.0-beta.2.md) |
| 0.2.0-beta.1 | 2026-10-14 | [Notes](https://github.com/harshp2008/spawn-at/blob/main/docs/release-notes/0.2.0-beta.1.md) |

Releases are published on [GitHub](https://github.com/harshp2008/spawn-at/releases). A tag that
contains a `-` is published as a pre-release.

## Sources

- `CHANGELOG.md` (the headings and dates above)
- `docs/release-notes/0.2.0-beta.1.md` to `docs/release-notes/0.2.0-beta.6.md`, `docs/release-notes/0.2.0.md`, `docs/release-notes/0.2.1.md` to `docs/release-notes/0.2.6.md`
- `.github/workflows/release.yml` (pre-release rule), the contributor rules ("Versions and releases")
