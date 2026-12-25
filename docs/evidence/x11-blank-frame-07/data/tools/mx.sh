#!/bin/sh
# mx.sh CELLFILE: run every cell of CELLFILE with lh.sh, restarting the private Shell after each crash.
# Cell line: ROUND EXT_DIR BIN_DIR CAP MODE DELAY DRAW N WAIT_MS HOLD_S MONITORS   (# starts a comment)
# CAP is "none" for an extension without the helper wait. Stops everything on any isolation failure.
here=$(cd "$(dirname "$0")" && pwd)
lh="$here/lh.sh"
cur_ext=""; cur_mon=""
sbfile="$here/rig/scratch/xflash02/priv/CURRENT"
up() {  # up EXT MON LABEL
  if [ -f "$sbfile" ]; then sh "$lh" stop "$3-old" || exit 9; fi
  sh "$lh" start "$1" "$3" "$2" || exit 9
  cur_ext=$1; cur_mon=$2
}
grep -v '^#' "$1" | while read -r round ext bin cap mode delay draw n waitms hold mon; do
  [ -n "$round" ] || continue
  # EXT_DIR and BIN_DIR are relative to this folder (the repo path has a space, which read would split)
  ext="$here/$ext"; bin="$here/$bin"
  echo "== cell $round $(basename "$ext") cap=$cap $mode $delay $draw n=$n $(date '+%T') load $(cut -d' ' -f1 /proc/loadavg)"
  if [ "$ext" != "$cur_ext" ] || [ "$mon" != "$cur_mon" ] || [ ! -f "$sbfile" ]; then up "$ext" "$mon" "$round"; fi
  setcap() { if [ "$cap" != none ]; then sh "$lh" cap "$cap" > /dev/null || exit 9; fi; }
  setcap
  first=0; crashes=0; asserts=0
  while [ $first -lt "$n" ]; do
    LH_FIRST=$first LH_HOLD=$hold sh "$lh" run "$round" "$bin" "$mode" "$delay" "$draw" $((n - first)) "$waitms"
    rc=$?
    last=$(tail -1 "$here/lh/runs.csv" | cut -d, -f2)
    case $rc in
      0) first=$n ;;
      8) crashes=$((crashes + 1)); first=$((last + 1))
         sh "$lh" stop "$round-crash$last" || exit 9
         [ $first -lt "$n" ] && { sh "$lh" start "$ext" "$round-r$first" "$mon" || exit 9; setcap; } ;;
      6) asserts=$((asserts + 1)); first=$((last + 1))
         sh "$lh" stop "$round-assert$last" || exit 9
         [ $first -lt "$n" ] && { sh "$lh" start "$ext" "$round-r$first" "$mon" || exit 9; setcap; } ;;
      *) echo "STOP: lh.sh run exit $rc"; exit 9 ;;
    esac
  done
  sh "$here/iso.sh" "after cell $round" >> "$here/isolation-04.log" || { tail -12 "$here/isolation-04.log"; echo "STOP after $round"; exit 9; }
  echo "== cell $round done: $crashes crash(es), $asserts assert(s) without abort in $n runs"
done
