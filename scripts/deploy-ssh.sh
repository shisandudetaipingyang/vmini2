#!/bin/sh
set -eu

target=${1:-root@192.168.15.244}
root=target/armv7-unknown-linux-musleabihf/release

for name in vmini-ui vmini-sync vmini-lifeline; do
	[ -f "$root/$name" ]
done

ssh "$target" 'mkdir -p /tmp/vmini2-pkg'
scp "$root/vmini-ui" "$root/vmini-sync" "$root/vmini-lifeline" deploy/install-kpw4.sh "$target:/tmp/vmini2-pkg/"
ssh "$target" 'sh /tmp/vmini2-pkg/install-kpw4.sh /tmp/vmini2-pkg'
