# How the commands were run

Build: `cargo build --release --locked` (cargo 1.98.1), then the docs with `cargo xtask docs-site`.

Set-up (a), no message bus:

```
env -i HOME=<tmp> XDG_CONFIG_HOME=<tmp>/config XDG_DATA_HOME=<tmp>/data XDG_RUNTIME_DIR=<tmp>/run \
  DBUS_SESSION_BUS_ADDRESS=unix:path=<tmp>/run/nobus PATH=/usr/bin:/bin spawn-at ...
```

A "fake GNOME session" adds `XDG_CURRENT_DESKTOP=GNOME XDG_SESSION_TYPE=wayland WAYLAND_DISPLAY=wayland-nope`.

Set-up (b), a private bus with no Shell on it: the same variables and the fake session, without
`DBUS_SESSION_BUS_ADDRESS`, run as `dbus-run-session -- spawn-at ...`.

Network blocked: `HTTPS_PROXY=http://127.0.0.1:9`.
