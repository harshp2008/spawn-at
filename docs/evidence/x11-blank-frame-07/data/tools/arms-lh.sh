#!/bin/bash
# arms-lh.sh REPS ROUNDS ARMS...: the original rig cases of 6.52/6.53 (slowwin-never, ffplay-black,
# xready helper running) at long caps, unfixed test copy (U) against the fixed one (F).
# Arms: U4 U6 U10 = helperext, cap 4000/6000/10000; F4 F6 F10 = helperext-fix, same caps.
# Unlike arms-tiers.sh, a private Shell crash does not end the run: it is counted, the rig is
# stopped, and the next arm starts. An isolation failure still stops everything.
set -u
here=$(cd "$(dirname "$0")" && pwd); cd "$here" || exit 1
reps=$1; rounds=$2; shift 2
res="$here/arms-lh.csv"; [ -f "$res" ] || echo "arm,round,cap,ext,suite_rc,abort,which_monitor,load_start,t_start" > "$res"
for r in $rounds; do for a in "$@"; do
  case $a in U*) ext="$here/helperext";; F*) ext="$here/helperext-fix";; *) echo "bad arm $a"; exit 9;; esac
  cap=$(( ${a#?} * 1000 ))
  w=0; while [ $w -lt 300 ] && ! awk '{ exit !($1 < 4) }' /proc/loadavg; do sleep 5; w=$((w+5)); done
  load=$(cut -d' ' -f1 /proc/loadavg); t0=$(TZ=Asia/Kolkata date '+%F %T')
  echo "start $a-r$r cap $cap load $load $t0"
  sh rig.sh start "$ext" "$a-r$r" > "start-$a-r$r.log" 2>&1 || { tail -5 "start-$a-r$r.log"; sh rig.sh stop "$a-r$r" | tail -1; echo "ARMS STOPPED at start $a-r$r"; exit 9; }
  sb=$(cat rig/scratch/xflash02/priv/CURRENT)
  mkdir -p "$sb/ready"
  echo "$cap" > "$sb/xready-cap"
  xr=$(sh rig/docs/evidence/x11-flash-03/tools/psh sh -c "'$here/xready' \"\$PSH_SB/ready\" '$here/xready-$a-r$r.jsonl' '$here/rig/scratch/xflash02/priv/CURRENT' >/dev/null 2>&1 & echo \$!")
  i=0; until [ -f "$sb/ready/.alive" ] || [ $i -ge 50 ]; do sleep 0.1; i=$((i+1)); done
  [ -f "$sb/ready/.alive" ] || { echo "STOP: xready did not start"; sh rig.sh stop "$a-r$r"; exit 9; }
  # CELLS (optional): which of the two cells to run, e.g. CELLS=never (an abort in the first cell
  # ends the arm, so the other cell is not reached)
  # shellcheck disable=SC2086
  bash suite.sh "$a-r$r" "$reps" ${CELLS:-never ffplay-black} > "suite-$a-r$r.log" 2>&1; rc=$?
  grep -E '^cell|STOP|SUITE' "suite-$a-r$r.log" | tail -4
  kill -TERM "$xr"
  sh rig.sh stop "$a-r$r" > "stop-$a-r$r.log" 2>&1 || { cat "stop-$a-r$r.log"; echo "ARMS STOPPED after $a-r$r (isolation)"; exit 9; }
  ab=$(grep -c 'should not be reached' "rig-shell-$a-r$r.log"); wm=$(grep -c "which_monitor >= 0" "rig-shell-$a-r$r.log")
  # a suite stop that is not a crash of the private Shell is a rig problem: stop and look
  if [ $rc != 0 ] && [ "$ab" = 0 ]; then tail -8 "suite-$a-r$r.log"; echo "ARMS STOPPED: $a-r$r failed without a Shell abort"; exit 9; fi
  echo "$a,$r,$cap,$(basename "$ext"),$rc,$ab,$wm,$load,$t0" >> "$res"
  echo "done $a-r$r: suite exit $rc, abort lines $ab, which_monitor $wm; $(tail -1 "stop-$a-r$r.log")"
done; done
echo "arms-lh done $(TZ=Asia/Kolkata date +%T)"
