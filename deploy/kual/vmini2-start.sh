#!/bin/sh
set -eu
mkdir -p /dev/shm/vmini2
cp /mnt/base-us/vmini2/bin/vmini-lifeline /dev/shm/vmini2/vmini-lifeline.tmp
chmod 755 /dev/shm/vmini2/vmini-lifeline.tmp
mv -f /dev/shm/vmini2/vmini-lifeline.tmp /dev/shm/vmini2/vmini-lifeline
cd /
exec /dev/shm/vmini2/vmini-lifeline "$@"
