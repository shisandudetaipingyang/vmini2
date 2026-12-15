#!/bin/sh
set -eu

base=/mnt/us/vmini2
slot=$(cat "$base/prev_slot")
case "$slot" in a|b) ;; *) echo "invalid prev_slot: $slot" >&2; exit 1 ;; esac
target=$base/slots/$slot

[ -d "$target" ]
[ -x "$target/vmini-lifeline" ]
ln -sfn "$target" "$base/current"
