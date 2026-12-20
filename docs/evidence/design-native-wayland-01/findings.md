# DESIGN-NATIVE-WAYLAND-01: findings

Labels: **MEASURED** = run, or read from this machine. **READ** = source code or documentation.
**GUESS** = reasoning, not tested.

## Verdict

Do not build a Wayland switch yet. On this laptop most toolkits choose Wayland by themselves. A check of
about 80 short runs should come first.

## What was found

1. Wayland gave 0 bad runs of 350 in the runs 03, 04 and 05: 40 with Chrome, 40 with Qt 5.15, 270 with GTK
   apps (MEASURED, earlier runs).
2. Every X11 run in those tests was forced onto X11 by the test tool. No run ever started an app without a
   switch (MEASURED). So the X11 numbers say how bad X11 is, not how often a user gets it.
3. The Chrome 159 that runs on this laptop uses Wayland without being told to (MEASURED,
   `data/laptop-facts.txt`).
4. The installed Qt 5.15.13 has the Debian patch that chooses Wayland on GNOME (READ, package changelog).
   Original Qt 5.15 does not.
5. A Wayland window is matched by its name only. Mutter 46 does not give it our startup id (READ). It
   worked in 40 of 40 runs with Chrome and Qt (MEASURED, run 05).
6. The switch can be used today without new code, because the app inherits spawn-at's environment (READ,
   `src/commands/spawn.rs:384`).
7. Some apps cannot be helped by any switch: Krita's flatpak, ONLYOFFICE's snap, Java apps, `rviz2` and
   xterm (MEASURED or READ, per app in the data file).

## Corrections

None. `x11-flash-05` recommends native launch for Qt and Chromium. That still holds for an app that starts
as X11. New is that this may be rare.

## Bugs found

None.

## Not sure

- What Qt 5, Qt 6, VS Code and Firefox really choose when spawn-at starts them.
- What happens when spawn-at is started without `XDG_SESSION_TYPE`, for example over SSH.
- How common X11 windows are for other users, on other Linux systems.

## Not run

- Any test of the design: the task was design only. No private GNOME Shell, no app started.
- `xlsclients` on the live session. The owner can run it.
- The Java and Arch Linux web pages. They refused the request.
- Rust and node tests: only Markdown and text files were added. CI runs them.

## How to undo

After a merge: `git revert -m 1 <merge commit>`. Only documents go away.
