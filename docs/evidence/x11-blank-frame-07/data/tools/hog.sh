#!/bin/sh
# hog.sh start N | stop: N busy shell loops (our own load, in place of the other jobs that loaded phase B).
# The pids go to hog.pids; stop signals exactly those pids, nothing matched by name.
here=$(cd "$(dirname "$0")" && pwd)
case $1 in
  start) : > "$here/hog.pids"; i=0; while [ $i -lt "$2" ]; do sh -c 'while :; do :; done' & echo $! >> "$here/hog.pids"; i=$((i+1)); done
         echo "hogs: $(tr '\n' ' ' < "$here/hog.pids")";;
  stop)  for p in $(cat "$here/hog.pids"); do kill -TERM "$p"; done; : > "$here/hog.pids"; echo "hogs stopped";;
esac
