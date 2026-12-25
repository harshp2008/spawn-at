#!/bin/sh
# lh.sh: the long-hold crash rig of CC-X11-LONGHOLD-CRASH-04. Throwaway.
#   lh.sh start EXT_DIR LABEL [MONITORS]   private Shell with EXT_DIR, no probe; MONITORS=2 adds a 2nd screen
#   lh.sh cap MS                           helper-copy only: hold every X11 window MS ms (no helper running)
#   lh.sh run ROUND BIN_DIR MODE DELAY DRAW N [WAIT_MS]   N runs of xlife; one CSV row per run
#   lh.sh stop LABEL
# A run: spawn-at spawn ... -- xlife MODE DELAY DRAW, then wait WAIT_MS (default 9000) and look at the
# private Shell: alive or not, and the lines of its log written during the run.
here=$(cd "$(dirname "$0")" && pwd)
tools=docs/evidence/x11-flash-03/tools
out="$here/lh"; mkdir -p "$out"
csv="$out/runs.csv"
[ -f "$csv" ] || echo "round,run,ext,bin,mode,delay_ms,draw,cap_ms,wait_ms,result,abort,which_monitor,disposed,no_handler,oversized,watchdog,load1,shell_pid,t_start" > "$csv"
cd "$here/rig" || exit 9
sb() { cat scratch/xflash02/priv/CURRENT 2>/dev/null; }
case "$1" in
start)
  . "$here/live-host.sh" || exit 9
  extra=""
  [ "${3:-}" = "" ] && { echo "usage"; exit 2; }
  if [ "${4:-1}" = 2 ]; then
    # Second virtual monitor: a copy of psh-start.sh with two --virtual-monitor options (throwaway rig only).
    sed 's/--virtual-monitor 1920x1080/--virtual-monitor 1920x1080 --virtual-monitor 1920x1080/g' $tools/psh-start.sh > $tools/psh-start-2mon.sh
    start=$tools/psh-start-2mon.sh
  else
    start=$tools/psh-start.sh
  fi
  DISPLAY="$LIVE_X" WAYLAND_DISPLAY="$LIVE_WL" EXT_SRC="$2" nice -n 10 sh $start > "$out/start-$3.log" 2>&1 || { cat "$out/start-$3.log"; exit 9; }
  i=0
  until sh $tools/psh gdbus call --session --dest org.gnome.Shell --object-path /org/gnome/Shell/Extensions/SpawnAt --method org.freedesktop.DBus.Properties.Get org.gnome.Shell.Extensions.SpawnAt ProtocolVersion >/dev/null 2>&1; do
    i=$((i+1)); [ $i -lt 100 ] || { echo "STOP: the extension did not load"; exit 9; }
    sleep 0.2
  done
  s=$(sb)
  for f in commit.js extension.js cloak.js; do
    [ "$(sha256sum "$2/$f" | cut -c1-64)" = "$(grep " \./$f\$" "$s/ext-sha256.txt" | cut -c1-64)" ] || { echo "STOP: $f in the rig is not the one asked for"; exit 9; }
  done
  echo "$2" > "$s/lh-ext"; echo "$3" > "$s/lh-label"
  # the extension's own timing log (SET_LOGGING), as xflash run does
  sh $tools/psh gdbus call --session --dest org.gnome.Shell --object-path /org/gnome/Shell/Extensions/SpawnAt --method org.gnome.Shell.Extensions.SpawnAt.SetLogging true >/dev/null || { echo "STOP: SetLogging failed"; exit 9; }
  sh "$here/iso.sh" "lh started, $3" >> "$here/isolation-04.log" || { tail -12 "$here/isolation-04.log"; echo "STOP start"; exit 9; }
  echo "rig up: $3 shell pid $(cat "$s/shell.pid") sandbox $s monitors ${4:-1}"
  ;;
cap)
  s=$(sb); [ -n "$s" ] || exit 9
  mkdir -p "$s/ready" && touch "$s/ready/.alive" && echo "$2" > "$s/xready-cap" && echo "cap $2 set in $s"
  ;;
run)
  round=$2; bin=$3; mode=$4; delay=$5; draw=$6; n=$7; waitms=${8:-9000}
  s=$(sb); [ -n "$s" ] || { echo "no rig"; exit 9; }
  ext=$(basename "$(cat "$s/lh-ext")"); cap=$(cat "$s/xready-cap" 2>/dev/null || echo none)
  [ -f "$s/ready/.alive" ] || cap=none
  mkdir -p "$out/bin-$round"; ln -sf "$bin/spawn-at" "$out/bin-$round/spawn-at"; ln -sf "$here/xlife" "$out/bin-$round/xlife"
  # LH_FIRST: index of the first run (to go on after a crash); LH_HOLD: seconds xlife stays (default 12)
  i=${LH_FIRST:-0}; end=$((i + n)); hold=${LH_HOLD:-12}
  while [ $i -lt "$end" ]; do
    pid=$(cat "$s/shell.pid")
    if ! kill -0 "$pid" 2>/dev/null; then echo "round $round: private Shell $pid is gone before run $i"; exit 7; fi
    log="$s/log/shell.log"; before=$(wc -c < "$log")
    # LH_LOADMAX (default 4): start a run only when the 1-minute load is under it; give up waiting
    # after 180 s and run anyway (the row keeps the load it started at).
    w=0; while [ $w -lt 180 ] && ! awk -v m="${LH_LOADMAX:-4}" '{ exit !($1 < m) }' /proc/loadavg; do sleep 5; w=$((w+5)); done
    load=$(cut -d' ' -f1 /proc/loadavg); t0=$(date '+%F %T.%3N')
    PATH="$out/bin-$round:$PATH" sh $tools/psh spawn-at spawn -c xlife --no-focus --anchor bottom-right --size 1000 700 -m 24 --json -- xlife "$mode" "$delay" "$draw" "$hold" \
      > "$out/$round-$i.out" 2> "$out/$round-$i.err" &
    cpid=$!
    # wait WAIT_MS in 100 ms steps, stop early if the Shell dies
    k=0; dead=0
    while [ $k -lt $((waitms / 100)) ]; do
      sleep 0.1; k=$((k+1))
      kill -0 "$pid" 2>/dev/null || { dead=1; break; }
    done
    sleep 0.3
    kill -0 "$pid" 2>/dev/null || dead=1
    # our own spawn-at child: only the pid we recorded, after it had its time
    if kill -0 "$cpid" 2>/dev/null; then kill -TERM "$cpid" 2>/dev/null; fi
    wait "$cpid" 2>/dev/null
    tail -c +$((before + 1)) "$log" > "$out/$round-$i.shell.log"
    seg="$out/$round-$i.shell.log"
    ab=$(grep -c 'code should not be reached' "$seg"); wm=$(grep -c "which_monitor >= 0" "$seg"); dp=$(grep -c 'already disposed' "$seg")
    nh=$(grep -c 'has no handler with id' "$seg"); ov=$(grep -c 'Window is oversized' "$seg"); wd=$(grep -c 'Watchdog deadline' "$seg")
    # assert: Mutter's which_monitor assertion was printed but the Shell lived on (a closed window
    # reached our placement code without the abort). The Shell is restarted after it (exit 6), because
    # iso.sh rightly refuses a private Shell log with that line.
    if [ $dead = 1 ] || [ "$ab" -gt 0 ]; then res=crash; elif [ "$wm" -gt 0 ]; then res=assert; else res=ok; fi
    echo "$round,$i,$ext,$(basename "$(dirname "$bin")")/$(basename "$bin"),$mode,$delay,$draw,$cap,$waitms,$res,$ab,$wm,$dp,$nh,$ov,$wd,$load,$pid,$t0" >> "$csv"
    echo "$round run $i: $res (abort $ab, which_monitor $wm, disposed $dp, no_handler $nh, load $load)"
    if [ $res = crash ]; then exit 8; fi
    if [ $res = assert ]; then exit 6; fi
    i=$((i+1))
  done
  ;;
stop)
  s=$(sb)
  [ -n "$s" ] && cp "$s/log/shell.log" "$out/shell-$2.log"
  sh $tools/psh-stop.sh "$2" 2>&1 | tail -2
  sh "$here/iso.sh" "lh stopped, $2" >> "$here/isolation-04.log" || { tail -12 "$here/isolation-04.log"; exit 9; }
  tail -1 "$here/isolation-04.log"
  ;;
esac
