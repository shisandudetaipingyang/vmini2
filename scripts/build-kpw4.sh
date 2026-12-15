#!/usr/bin/env bash
set -euo pipefail
export PATH="/root/.cargo/bin:$PATH"
for tool in cargo rustc rustup arm-linux-gnueabihf-gcc arm-linux-gnueabihf-objdump qemu-arm; do
  command -v "$tool" >/dev/null 2>&1 || { echo "MISSING_TOOL=$tool" >&2; exit 1; }
done
rustup target list --installed | grep -q '^armv7-unknown-linux-musleabihf$'
cargo test --workspace
CARGO_TARGET_ARMV7_UNKNOWN_LINUX_MUSLEABIHF_RUNNER="qemu-arm -cpu cortex-a9" \
  cargo test --workspace --target armv7-unknown-linux-musleabihf
cargo build --release --target armv7-unknown-linux-musleabihf -p vmini-ui -p vmini-sync -p vmini-lifeline
for elf in \
  target/armv7-unknown-linux-musleabihf/release/vmini-ui \
  target/armv7-unknown-linux-musleabihf/release/vmini-sync \
  target/armv7-unknown-linux-musleabihf/release/vmini-lifeline; do
  IDIV=$(arm-linux-gnueabihf-objdump -d "$elf" | grep -cE '\b[su]div\b' || true)
  SIZE=$(stat -c%s "$elf")
  echo "ELF=$elf SIZE=${SIZE}B IDIV_COUNT=$IDIV"
  test "$IDIV" -eq 0
done
mkdir -p out
timeout 30 qemu-arm -cpu cortex-a9 target/armv7-unknown-linux-musleabihf/release/vmini-ui --sim out/vmini2_sim.pgm
timeout 30 qemu-arm -cpu cortex-a9 target/armv7-unknown-linux-musleabihf/release/vmini-sync --self-check
timeout 30 qemu-arm -cpu cortex-a9 target/armv7-unknown-linux-musleabihf/release/vmini-lifeline --dry-run
test -s out/vmini2_sim.pgm
echo "ALL_VMINI2_GATES_OK"
