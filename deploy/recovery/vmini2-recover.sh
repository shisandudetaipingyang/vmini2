#!/bin/sh
set -eu
killall vmini-ui 2>/dev/null || true
killall vmini-lifeline 2>/dev/null || true
/sbin/start framework >/dev/null 2>&1 || start framework >/dev/null 2>&1 || true
/sbin/start lab126_gui >/dev/null 2>&1 || start lab126_gui >/dev/null 2>&1 || true
rm -rf /dev/shm/vmini2
