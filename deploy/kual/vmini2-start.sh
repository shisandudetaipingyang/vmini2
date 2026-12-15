#!/bin/sh
set -eu
mkdir -p /dev/shm/vmini2
SRC=
for cand in \
  /mnt/base-us/vmini2/current/vmini-lifeline \
  /mnt/us/vmini2/current/vmini-lifeline \
  /mnt/base-us/vmini2/bin/vmini-lifeline; do
  if [ -x "$cand" ]; then
    SRC="$cand"
    break
  fi
done
[ -n "$SRC" ] || { echo "vmini-lifeline not found" >&2; exit 1; }
cp "$SRC" /dev/shm/vmini2/vmini-lifeline.tmp
chmod 755 /dev/shm/vmini2/vmini-lifeline.tmp
mv -f /dev/shm/vmini2/vmini-lifeline.tmp /dev/shm/vmini2/vmini-lifeline
cd /
exec /dev/shm/vmini2/vmini-lifeline "$@"
