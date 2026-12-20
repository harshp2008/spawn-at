# DOCS-DATES-01: "Created" and "Last updated" on every docs page

Read `findings.md` first.

| Item | Value |
| :-- | :-- |
| When | 2026-12-20, about 10:37 to 10:50 IST |
| Model | Claude Opus 5.5 |
| Branch | `docs/dates-created-updated`, from `main` `0305097` |
| First commit | `dfd3744` (the dates step) |
| Last commit with a change to the site or the tools | `b920552` |
| Software | Starlight 0.42.6, Astro 7.4.0, node v24.24.0, git 2.43.0 |

| File | What it holds |
| :-- | :-- |
| `findings.md` | what was built, how it was checked, what is not known |
| `data/pages-against-git.txt` | the dates on the built pages against the dates in git |
| `data/shallow-clone.txt` | what happens in a clone without the full history |
| `data/checks.txt` | node, fmt, clippy, cargo test and site build results |
