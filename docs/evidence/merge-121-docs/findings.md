# What we found merging the 0.2.5 release record

## In one place

The release record is on `main`, and the v0.2.5 release page now tells you to choose "Downgrade in
place" if you go back to 0.2.4. Nothing was installed. If you use spawn-at, nothing in the program
changed.

## Seen

MEASURED (`data/pre-merge.txt`, `data/scope.txt`). #121 changed documents only, and its checks
passed on the head that was merged.

MEASURED (`data/after-merge.txt`). On `main` at `963d4f0`, 1411 Rust tests passed with 0 failed and
5 ignored, and 305 of 305 node tests passed. These ran on GitHub.

MEASURED (`data/release-edit.txt`, `data/site-live.txt`). The release text has the new sentence. The
two live docs pages have it too.

MEASURED (`data/pr122-conflicts.txt`). The cleanup branch merged cleanly with the old `main`. With
the new `main` it conflicts in three documents.

READ (`src/platform/upgrade.rs` at `v0.2.4`). When the installed version is newer, the installer's
default is to change nothing. "Downgrade in place" is the second item.

## Not run

- Any test on the laptop, any install, upgrade, downgrade or log-out, any GNOME Shell.

## Not sure

- That the question appears as read when the command is piped into `bash`. It was not tried.

## Corrections

- none. The release record got dated updates where later steps made it out of date.
