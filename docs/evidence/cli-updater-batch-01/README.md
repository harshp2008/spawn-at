# CLI-UPDATER-BATCH-01: seven CLI and updater issues (#52, #61, #62, #92, #54, #91, #53)

Read `findings.md` first.

| Item | Value |
| :-- | :-- |
| When | 2026-12-24, started 10:52 IST (end time in `findings.md`) |
| Model | Claude Sonnet 5.6, unattended queue run `spawn-at-cli-issues` |
| Branch | `fix/cli-updater-batch`, from `main` `9aa9458` |
| Machine | `harsh`: Intel Core Ultra 7 155H, 16 cores, 22 threads, 22 GiB RAM |
| System | Ubuntu 24.04.5, GNOME Shell 46.0 (Wayland), kernel 7.0.0-56-generic |
| Tools | rustc 1.98.1, cargo 1.98.1, node v24.24.0, npm 11.21.3, git 2.43.0, curl 8.5.0 |
| Load at start | 9.42 (1 min), 16 `claude` processes, other runs building on this machine |

No install, no log-out and no live or private GNOME Shell. Nothing was installed over the
machine's spawn-at binary or extension.

| File | What it holds |
| :-- | :-- |
| `findings.md` | what was changed, the choices and their undo, what was not run |
| `data/` | test counts and command output |

Test commands were run through a wrapper that gives them a throwaway `HOME` and a private D-Bus
session bus, so no test could reach the real config file or the live Shell.
