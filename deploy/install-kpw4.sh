#!/bin/sh
set -eu

pkg=$1
base=/mnt/us/vmini2
slots=$base/slots

mkdir -p "$slots/a" "$slots/b"

active=
if [ -L "$base/current" ]; then
	active=$(readlink "$base/current" 2>/dev/null || true)
	active=${active##*/}
fi

case "$active" in
	a) inactive=b ;;
	*) inactive=a ;;
esac

for name in vmini-ui vmini-sync vmini-lifeline; do
	cp "$pkg/$name" "$slots/$inactive/$name"
	chmod +x "$slots/$inactive/$name"
done

"$slots/$inactive/vmini-sync" --self-check
echo "$active" > "$base/prev_slot"
ln -sfn "$slots/$inactive" "$base/current"
