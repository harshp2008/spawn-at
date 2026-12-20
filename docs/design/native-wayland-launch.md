# Starting apps as native Wayland windows

Design proposal, 2026-12-20. Nothing here is built. Labels: **MEASURED** = run, or read from this
machine, with the source named. **READ** = read in source code or documentation. **GUESS** = reasoning,
not tested.

## Result of step 1 (2026-12-20)

Added after the run. The text below this section is the proposal as it was written before. Data:
[`docs/evidence/native-wayland-choice-01/`](../evidence/native-wayland-choice-01/findings.md).

**Advice: drop the feature.** By the rule in section 6, it is abandoned if all 60 runs of part A are
Wayland windows. They are.

| App | Normal log-in: Wayland | Normal log-in: X11 | Without `XDG_SESSION_TYPE`: Wayland | Without it: X11 |
| :-- | --: | --: | --: | --: |
| Qt 5 Assistant | 10 of 10 | 0 | 0 | 5 of 5 |
| Qt 6 Assistant | 10 of 10 | 0 | 5 of 5 | 0 |
| Chrome 159 | 10 of 10 | 0 | 0 | 5 of 5 |
| VS Code 1.138 | 10 of 10 | 0 | 0 | 5 of 5 |
| GNOME Text Editor | 10 of 10 | 0 | not in the plan | not in the plan |
| eog | 10 of 10 | 0 | not in the plan | not in the plan |
| Extra: `ffplay` (SDL 2) | 0 | 5 of 5 | not run | not run |
| Extra: Firefox 158, without the snap wrapper | 5 of 5 | 0 | not run | not run |

All numbers are MEASURED. In a normal log-in, 0 of 60 runs of the six apps had a bad frame.

- **`ffplay` is the only app that picked X11.** 2 of its 5 runs had a blank frame, for 13 ms at most. If you
  start SDL 2 apps with spawn-at, `SDL_VIDEODRIVER=wayland` in front of the command may be enough (not
  run).
- **Part B:** without the variable, 7 of 15 runs of Qt 5, Chrome and VS Code had blank frames, up to
  161 ms. As section 6 says, a warning about the missing variable is the better fix for that.
- **A bug in the way Qt windows grow on Wayland.** When the app opened at 700x500 and was asked for 1100x760,
  3 of 5 runs kept the old size and were placed for it. More Qt windows on Wayland would mean more of
  this.
- **Step 0 can miss apps.** `xlsclients` did not list `ffplay` in 5 of 5 runs.

**If the owner wants step 2 anyway:** for `ffplay` alone about 105 runs (30 controls, 20 on X11, 40 with the
flag, 15 failure cases), about 13 minutes at 7 seconds each (GUESS). For the apps of the plan it
stays at 285 runs. They take longer than the 40 minutes given below, because a VS Code run took 22 seconds
(MEASURED). Building the flag comes on top.

## Summary

The idea: when spawn-at starts a Qt or Chromium app, start it as a Wayland app and not through XWayland
(the layer that lets old X11 apps run on Wayland). That would avoid the black first frame that PR #95
cannot fix.

**Recommendation: do not build it yet. First check which apps still start as X11 windows when nobody
tells them to.** On this laptop the answer may be "almost none":

- The Chrome that runs here today uses Wayland, and nobody asked it to (MEASURED).
- The Qt 5 installed here has a patch that makes it choose Wayland on GNOME (READ).
- Every X11 number in our evidence comes from tests that **forced** the app onto X11 (MEASURED).

The check is about 80 short runs, 11 minutes. If some apps you use do start as X11, the smallest useful
feature is an opt-in flag on `spawn`. The same result is possible today without new code:

```
QT_QPA_PLATFORM=wayland spawn-at spawn --size 1000 700 -- assistant
spawn-at spawn --size 1200 800 -- google-chrome --ozone-platform=wayland
```

## At a glance

| Toolkit | Bad frames on X11, with the PR #95 gate | Bad frames on Wayland | What it picks by itself here | Would a switch help? |
| :-- | :-- | :-- | :-- | :-- |
| Chromium (Chrome 159) | 18 of 20 cold, 2 of 4 warm | 0 of 40 | Wayland (MEASURED) | No, already native |
| Qt 5.15 | 5 of 20, then 3 of 4 cold and 2 of 4 warm | 0 of 40 | Wayland (READ) | Probably not here |
| Qt 6.4 | not measured | not measured | Wayland (READ) | Probably not |
| GTK 3 and 4 | eog 0 of 60, editor 5 of 100, calculator 5 of 40 | 0 of 270 | Wayland (MEASURED) | No |
| Electron 38 and newer | not measured (0 of 1 without the gate) | not measured | Wayland (READ) | Probably not |
| Firefox 158 (snap) | not measured | not measured | not checked | Not known |
| SDL 2 | not measured | not measured | X11 (READ) | Maybe |
| Java Swing | 0 of 20 | not possible | X11 only (MEASURED) | No |
| Apps that only do X11 (xterm) | 0 of 20 | not possible | X11 only | No |

## 1. What the evidence says

All numbers are from a private GNOME Shell 46.0 without a real screen. "Bad" means that at least one
visible frame was blank or had the wrong size.

**On Wayland: 0 bad runs of 350 (MEASURED).**

| Run | Wayland runs | Bad | Apps |
| :-- | --: | --: | :-- |
| `x11-flash-03` | 100 | 0 | editor, calculator, eog, Qt Assistant, Chrome: 20 each |
| `x11-flash-04` | 120 | 0 | editor, calculator, eog: 60 before the gate and 60 after |
| `x11-flash-05` | 130 | 0 | editor 30, calculator 40, eog 20, Qt Assistant 20, Chrome 20 |

So Chromium was measured on Wayland (40 runs), and so was Qt 5.15 (40 runs). In run 05 the final size was
right in 130 of 130. In run 03 one Qt run of 20 ended at 700x500, the other size used in that test.

**On X11 (MEASURED).** The PR #95 gate waits until the picture has the right size. It cannot see a frame
that has the right size but is still black.

| App | Without the gate | With the gate | Source |
| :-- | :-- | :-- | :-- |
| Chrome, cold start | 19 of 20, 18 of 20 | 18 of 20 | 03, 04 |
| Chrome, already running | 3 of 4 | 2 of 4 | 05 |
| Qt Assistant, cold start | 16 of 20, 16 of 20, 2 of 4 | 5 of 20, 3 of 4 | 03, 04, 05 |
| Qt Assistant, warm | 1 of 4 | 2 of 4 | 05 |
| Text editor (GTK 4) | 39 of 100 wrong size, 9 more blank | 5 of 100 | 05 |
| Calculator (GTK 4) | 37 of 40 | 5 of 40 | 05 |
| eog (GTK 3) | 33 of 60 | 0 of 60 | 04 |

**The gap that matters most.** The test tool sets `QT_QPA_PLATFORM=xcb`, `GDK_BACKEND=x11` or
`--ozone-platform=x11` for every X11 run (MEASURED: `x11-flash-03/tools/src/run.rs` on branch
`exp/x11-flash-05-ds`, lines 148 and 326). No run ever started an app **without** a switch and noted what
it chose. So we know how bad X11 is. We do not know how often a user gets X11.

**Other gaps:** Qt 6, Electron and Firefox on Wayland, a real screen, a busy machine, other GNOME
versions, and typing, copy and paste or drag and drop.

## 2. How spawn-at starts an app today

1. `run_spawn_with` in `src/commands/spawn.rs` makes a launch key and an app name (`resolve_id`, from the
   `.desktop` files, or `--class`).
2. It tells the extension which app name to expect and where the window goes ("arm").
3. It builds the command at `spawn.rs:384`. The arguments are passed on unchanged. The app inherits
   spawn-at's own environment. Two variables are added: `XDG_ACTIVATION_TOKEN` and `DESKTOP_STARTUP_ID`,
   both with the launch key.
4. It starts the app and waits for the extension to say which window it took.

**Where a switch would go (READ):** between `cmd.args` and the loop over `launch_env` at
`spawn.rs:385-390`. A small function would take the program name and return extra variables or arguments.
Nothing in the D-Bus protocol would change.

**How the extension knows the window is ours (READ, `extension.js:419-460`).** It compares the armed name
with four things: the startup id, the window class, the GTK application id and the sandbox id. Capital
letters do not matter, and a part of the name is enough. The process id is not used here.

**Does that work for a Wayland window?** Yes, with one difference:

- The class comes from the Wayland "app id" (READ, mutter 46.2 `meta-wayland-xdg-shell.c:288`). In run 05,
  the class was empty when the window was created. The window was recognised a little later: 28 ms for Qt
  Assistant and 246 ms for Chrome (middle value of 20 runs each, longest 682 ms). All 40 windows were
  claimed and placed (MEASURED).
- The startup id is **not** available. Mutter 46 does not copy our key to a Wayland window (READ, the same
  source: `meta-wayland-activation.c` looks the key up among launches it knows, and ours is not one).
- So on Wayland the **name is the only link**. If an app uses another name on Wayland than on X11, the
  window is not recognised, and it opens unplaced. The fix for the user is `--class`.

## 3. The switch for each toolkit

| Toolkit | Switch | Falls back to X11? | Default on Ubuntu 24.04, GNOME 46 |
| :-- | :-- | :-- | :-- |
| GTK 3, GTK 4 | `GDK_BACKEND=wayland,x11` | Yes, tried in order (READ, GTK docs) | Wayland. MEASURED: the Wayland test runs set no switch |
| Qt 5.15 | `QT_QPA_PLATFORM="wayland;xcb"` | Yes, tried in order (READ, Qt source) | Wayland. READ, see below. The switch itself is MEASURED: 40 runs with plain `wayland` |
| Qt 6.4 | the same | Yes (READ) | Wayland first, then X11 (READ, Qt 6.4.2 source) |
| Chromium, Chrome | `--ozone-platform=wayland` | Not known | Wayland for Chrome 159 (MEASURED) |
| Electron | `--ozone-platform=wayland` | Not known | Wayland since version 38 (READ, Electron's list of breaking changes, read through a summary) |
| Firefox | `MOZ_ENABLE_WAYLAND=1` | Not known | Not checked |
| SDL 2 | `SDL_VIDEODRIVER=wayland,x11` | Yes (GUESS) | X11 (READ, SDL 2 FAQ) |
| SDL 3 | not needed | - | Wayland (READ, SDL 3 docs) |
| Java (AWT, Swing) | none | - | X11 only. MEASURED: the installed Java 21 and 25 contain no Wayland toolkit |

**Feature flags for Chromium.** None was needed: 20 of 20 runs in run 05 were native with
`--ozone-platform=wayland` alone (MEASURED). Older versions needed `--enable-features=UseOzonePlatform`
(GUESS).

**How Chrome's default was checked (MEASURED).** The main process of the running Chrome 159 has no
`ozone` switch, and no such variable is set. Its 45 child processes all carry
`--ozone-platform=wayland`, which Chrome adds itself.

**How Qt 5's default was checked (READ).** Original Qt 5.15 ignores Wayland on GNOME and uses X11. Debian
and Ubuntu changed that. The changelog of the installed package says "Backport upstream patch to use
Wayland platform plugin on GNOME Wayland sessions by default" (version 5.15.6+dfsg-3; 5.15.13 is
installed). The warning text of the old rule is not in the installed library. No Qt 5 app was started to
confirm it.

**One catch.** Qt 5 decides by the variable `XDG_SESSION_TYPE`. If spawn-at is started from a place
without it, for example over SSH or from a system service, Qt 5 may still choose X11 (GUESS).

**Installed here (MEASURED):** Chrome 159, VS Code 1.138 (Electron 42), Firefox 158 (snap), GTK 3.24.41
and 4.14.5, Qt 5.15.13 and 6.4.2 with their Wayland plugins, SDL 2.30, Java 21 and 25.

**Not checked:** what each app really chooses when started by spawn-at. That is the check in section 6.

## 4. What can go wrong

| Case | Concrete example | What spawn-at should do |
| :-- | :-- | :-- |
| The app has no Wayland support | `xterm`. Also any Java Swing app | Start it as it is. The X11 gate handles it. Nothing to say unless the user asked for Wayland: then one warning |
| The app forces X11 itself | `rviz2` (Qt 5, a robotics viewer installed here). Its program file holds code that reads `XDG_SESSION_TYPE` and sets `QT_QPA_PLATFORM` to `xcb` (READ, from its text strings). Our switch would be overwritten | The same: fall back to the gate, and warn |
| Flatpak without Wayland access | Krita. Its package allows only X11 and removes `QT_QPA_PLATFORM` (MEASURED: `flatpak info --show-permissions`). The switch never reaches it | The same |
| Snap that turns Wayland off | ONLYOFFICE. Its snap sets `DISABLE_WAYLAND=1` (MEASURED: `snap.yaml`) | The same |
| The app is already running | Chrome is open as an X11 app. `spawn-at spawn --native-wayland -- google-chrome` only asks that Chrome for a new window. The window is X11 again, and the switch does nothing (GUESS for the mix; MEASURED that a warm Chrome takes the launch over) | Place the window as usual and warn: "Chrome was already running with X11. Close it fully to switch." Never start a second profile |
| The app remembers an X11 setting | The user once set Chrome's "Ozone platform" flag to X11 in its settings page | The command-line switch should win (GUESS). If the window is still X11, warn |
| Wrapper scripts | `code` is a shell script that starts the real program, and `google-chrome` is one too (MEASURED). `-- env FOO=1 assistant` hides the program name behind `env` | Variables pass through scripts. Extra arguments are only safe for names we know. With an unknown name: add nothing and say so |
| The name changes on Wayland | An app has the class `Foo` on X11 and the app id `org.foo.Foo` on Wayland. This one still matches, because a part of the name is enough. A completely different name does not | Warn as today ("Timed out waiting for window to map") and suggest `--class` |
| The app starts and then crashes on Wayland | An old Qt 5 app with broken OpenGL on Wayland | Do not start it again by ourselves. A second start could do things twice |

**Why "refuse" is never the answer:** the user wants the window. An X11 window with a short black frame is
better than no window.

**A detail that costs work.** To warn, spawn-at must know whether the window ended up as X11 or Wayland.
The extension knows, but its window list does not say so (READ, `GetWindows`). One extra field would be
needed in the extension, in both copies.

## 5. Options

| Option | What the user does | Good | Bad |
| :-- | :-- | :-- | :-- |
| 0. Only document it | `QT_QPA_PLATFORM=wayland spawn-at spawn -- assistant` | No code, works today | The user must know the switch for each toolkit |
| (a) Flag per spawn | `spawn-at spawn --native-wayland -- assistant` | Clear, nothing changes for others, easy to remove | Must be typed each time |
| (b) List in the config file | `native_wayland = ["assistant", "stacer"]` | Set once | A forgotten entry causes a puzzle months later |
| (c) Automatic | Nothing | Best if it works | spawn-at must guess the toolkit. For Krita it would guess Qt and be wrong |
| (d) Flag first, automatic later | As (a) at first | Evidence before magic | Two steps |

**Recommendation: option 0 now, and the check in section 6. Build (a) only if the check finds apps you use
that start as X11 and can do Wayland.** I would not plan (c). Toolkits are moving to Wayland by
themselves, so an automatic guess would help fewer apps every year.

### Decisions for the owner

**1. Build it now, or check first?** Example: you start Chrome with spawn-at. It is already a Wayland
window, so a new flag would change nothing. *Recommendation: check first.*

**2. If we build it, who switches it on?** Example: with a flag, `--native-wayland` affects only that one
start. With "automatic", spawn-at sees that Krita uses Qt and adds a Qt switch, which the Krita package
throws away, and you wonder why nothing happens. *Recommendation: the flag.*

**3. Which apps does the flag support at first?** Example: Qt and Chromium were each measured in 40 Wayland
runs with 0 bad. `ffplay` (SDL 2) was never measured. If the flag accepts everything, we promise
something we did not test. *Recommendation: only Qt and the Chromium family. For any other app the flag
prints "not supported for this app" and starts it normally.*

**4. What happens when the app cannot use Wayland?** Example:
`spawn-at spawn --native-wayland -- flatpak run org.kde.krita`. Choices: open it as an X11 window without a
word, open it and print one line, or refuse. *Recommendation: open it and print one line. This needs the
extra field in the extension from section 4, so it is a new extension version and a log-out.*

**5. What happens when the app is already running with X11?** Example: an X11 Chrome is open with your
tabs. We could start a second Chrome with another profile to get a Wayland window, but your log-ins and
bookmarks would be missing. *Recommendation: use the running Chrome, place the window, and print one
line.*

### Things I would decide myself

- The name `--native-wayland`.
- If you already set `QT_QPA_PLATFORM` yourself, your value wins.
- Qt gets `wayland;xcb`, not `wayland`, so it can fall back by itself.
- The flag does nothing on Sway, X11 sessions, Windows and macOS, and says so.
- `--json` gets a field that says which kind of window it was.

## 6. Test plan (not run)

It uses the existing test tool: `docs/evidence/x11-flash-03/tools` and `x11-flash-05/tools` on branch
`exp/x11-flash-05-ds` (they are not on `main`). Private GNOME Shell, capture mode, the same meaning of
"bad", the same log of the window kind. The tool needs one change: a third mode that sets **no** switch.

### Step 0: a one-minute look by the owner

Open the apps you normally start with spawn-at, then run `xlsclients` in a terminal (it is installed). It
lists the apps that use X11. If none of yours is in the list, you can stop here. It was not run for this
design, because it talks to the live session.

### Step 1: what do apps choose by themselves?

| Part | Apps | Sizes | Runs per size | Runs |
| :-- | :-- | :-- | --: | --: |
| A. Session variables as in a normal log-in | Qt 5 Assistant, Qt 6 Assistant, Chrome, VS Code, text editor, eog | 700x500, 1100x760 | 5 | 60 |
| B. `XDG_SESSION_TYPE` removed | Qt 5 Assistant, Qt 6 Assistant, Chrome, VS Code | 700x500 | 5 | 20 |

Count per app: Wayland or X11, bad runs, final size right, position right. Part A must set
`XDG_SESSION_TYPE=wayland`, because the private Shell may not.

- **Abandon the feature** if all 60 runs of part A are Wayland. Then write option 0 into the docs.
- **Part B only:** if apps choose X11 only there, the better fix is to warn about the missing variable.
- **Go on to step 2** if an app that you use chooses X11 in part A.

### Step 2: only if the flag is built

| Part | What | Runs |
| :-- | :-- | --: |
| Controls | the two known ones: xterm without waiting must be bad (10), the native editor must be good (20) | 30 |
| X11 side | 4 apps (Qt 5, Qt 6, Chrome, VS Code), 2 sizes, 10 each, forced X11 with the gate | 80 |
| Flag side | the same 4 apps and sizes, 20 each, started so that they would choose X11, plus the flag | 160 |
| Failure cases | xterm, an X11 Chrome already running, `env` in front of the app: 5 each | 15 |

- **Works:** for each app, 40 of 40 windows are Wayland, 0 of 40 are bad, at least 39 of 40 have the right
  size and 40 of 40 the right place. In the failure cases, 15 of 15 windows still open and are placed.
- **Abandon for that app:** 2 or more bad runs of 40, any window that is not recognised, or any crash.
- **Not valid:** a control gives the wrong answer. Then repeat, do not count.
- 0 bad of 40 means that the true rate is most likely below 8%. It does not mean zero.

### Cost

| Step | Runs | Time | Processor time |
| :-- | --: | :-- | :-- |
| 1 | 80 | about 11 minutes | about 35 minutes |
| 2 | 285 | about 40 minutes | about 2 hours |

The time per run is MEASURED: 20 native runs took 2 min 8 s (Qt), 2 min 44 s (Chrome) and 2 min 3 s
(editor), so 6 to 8 seconds each. The processor time is a GUESS: about 3 busy cores, from the load of 2.3 to 3.4
during the Qt runs. Building the tool comes on top.

## 7. Risks

- **It may help nobody here.** This is the main risk. See the summary.
- **Other users are different.** Other Linux systems may ship Qt 5 without the Debian patch, or an older
  Chrome. There the flag could help. We have no numbers about such users.
- **The app may behave differently on Wayland.** Title bars can look different, and an app can no longer
  place its own windows or watch the whole screen. People would blame spawn-at. Typing, copy and paste and
  drag and drop were never tested.
- **The extension.** The flag alone does not touch it. The warning in decision 4 does: both copies, a new
  release and a log-out for every user.
- **The documentation.** The `spawn` page, the configuration page, the known limits, the CLI reference, the
  tests of the `--help` text and the changelog would change.
- **Upkeep.** Switches change. Electron removed the variable `ELECTRON_OZONE_PLATFORM_HINT` in version 38
  (READ, through a summary). Each change would be our bug.
- **No real screen.** All numbers come from a Shell without a display.

### What would make it not worth doing

1. Step 1 shows that the apps you use are native already.
2. The only X11 apps left are those that cannot do Wayland: Krita's package, ONLYOFFICE's snap, Java,
   `rviz2`, xterm. No switch helps them. For them the PR #95 gate is the answer.
3. The black frame on X11 turns out to be too short to see on a real screen. That was never measured.

## Sources

- Evidence: `docs/evidence/x11-flash-03`, `x11-flash-04` and `x11-flash-05`, each `findings.md`; also
  `x11-flash-05/checkpoint-D.md`. Facts about this laptop: `docs/evidence/design-native-wayland-01/data/`.
- Code: `src/commands/spawn.rs`, `src/platform/linux/gnome/driver.rs`, `src/platform/linux/xdg.rs`,
  `assets/gnome/modern/extension.js`; mutter 46.2 source.
- Web, read on 2026-12-20:
  [GTK 4](https://docs.gtk.org/gtk4/running.html),
  [Qt 5.15 source](https://raw.githubusercontent.com/qt/qtbase/5.15/src/gui/kernel/qguiapplication.cpp),
  [Qt 6.4.2 source](https://raw.githubusercontent.com/qt/qtbase/v6.4.2/src/gui/kernel/qguiapplication.cpp),
  [Debian's Qt 5 patch](https://salsa.debian.org/qt-kde-team/qt/qtbase/-/raw/master/debian/patches/gnome_wayland.diff),
  [Electron breaking changes](https://www.electronjs.org/docs/latest/breaking-changes),
  [SDL 2 FAQ](https://wiki.libsdl.org/SDL2/FAQUsingSDL),
  [SDL 3 Wayland](https://wiki.libsdl.org/SDL3/README-wayland).
- Chromium's own [Ozone page](https://chromium.googlesource.com/chromium/src/+/main/docs/ozone_overview.md)
  says that Chrome uses X11 by default. That does not match Chrome 159 on this laptop. The page has no
  date, so the measurement is used.
