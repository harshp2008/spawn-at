# Design: how flash watch records could reach us

**Status:** not decided. Nothing is sent today, and no code to send exists. This page lists the
options so the owner can choose. Written 2026-12-25 in run `flash-diagnostics-01`.

## What would be sent

One line of `~/.local/state/spawn-at/flash-watch/records.jsonl` per spawn. A line is about
1.5 KB. It holds no screenshot, window content, title, app id, path, user name or host name (see
the guide's Flash watch page, `docs-site/src/content/docs/flash-watch.md`). It does hold the CPU model,
RAM, graphics chip numbers, kernel and system version and the program's file name. Together these
can narrow down a machine, so they still need the user's yes before anything leaves the machine.

## Options

| | A. Manual report file | B. Small server on the TV box over the tailnet | C. Public endpoint |
| :-- | :-- | :-- | :-- |
| How | `spawn-at flash-watch report` writes one file; the user looks at it and sends it themselves (issue, email). | The CLI posts records to a tiny HTTP service on the owner's TV box, reachable only inside the owner's tailnet. | The CLI posts records to a public HTTPS URL (a small server or a serverless function). |
| Who can send | Anyone | Only machines in the owner's tailnet | Anyone |
| Privacy | Best: the user sees every byte and chooses the channel. | Good: data stays on the owner's hardware; only his own machines can reach it. | Weakest: a public service receives IP addresses with the records, and needs a privacy policy. |
| Cost | None | None in money; the TV box must stay up, and the service needs a small store. | Hosting (free tiers exist), a domain or TLS, abuse limits, and someone to watch it. |
| Effort | Small: one command, a file format, docs. | Medium: the service, a queue in the CLI, retries, tailnet setup. | Largest: the service, rate limits, auth or signing, a privacy policy, deletion requests. |
| Data volume | Low: only when users bother | Low: only the owner's machines | Potentially high, and noisy |
| Undo | Delete the command | Stop the service | Shut the endpoint; copies already sent stay |

## Recommendation

Start with A. It needs no server, sends nothing by itself, and fits "nothing is sent anywhere"
in the notice users already agreed to. B is a good second step for the owner's own laptops only.
C should wait until there are users outside the tailnet who want to help, and until there is a
privacy policy. Any option that sends must raise `NOTICE_VERSION` in
`crates/spawn-at-core/src/flash_watch.rs` and ask again, because the notice says nothing is sent.

Owner decision needed: pick one, or none.
