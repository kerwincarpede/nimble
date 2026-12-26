#!/bin/bash
# Runs the desktop tests on a real Hyprland in a throwaway virtual machine.
# Usage: run.sh [part of a case's name]
# Build the suite first: npm run test:desktop -- --build, from src/nimble.
# Without /dev/kvm the machine is emulated, which is too slow for most cases.
set -euo pipefail
filter=${1:-}
here=$(cd "$(dirname "$0")" && pwd)
tree=$(cd "$here/../../.." && pwd)
image=${NIMBLE_DESKTOP_IMAGE:-nimble-hyprland-vm}
job=$(mktemp -d)
trap 'rm -rf "$job"' EXIT
# The Arch archive sometimes fails downloads for a minute or more, so a failed
# build shows why, then runs again after a longer wait each time.
build() {
  docker build --progress=plain --tag "$image" "$here" > "$job/build" 2>&1 || { tail -n 40 "$job/build" >&2; return 1; }
}
for wait in 30 60 120 stop; do
  if build; then break; fi
  if [ "$wait" = stop ]; then exit 1; fi
  echo "The image did not build. Trying again in $wait seconds." >&2
  sleep "$wait"
done

binary=${NIMBLE_DESKTOP_TESTS_BINARY:-$tree/src/nimble/src-tauri/target/debug/desktop-tests}
mkdir -p "$tree/.playwright-mcp"
printf 'TREE=%q\nBINARY=%q\nFILTER=%q\n' "$tree" "$binary" "${filter:+$(printf %q "$filter")}" > "$job/settings"
kvm=()
accelerate=(-accel tcg,thread=multi -cpu max)
if [ -w /dev/kvm ]; then
  kvm=(--device /dev/kvm --group-add "$(stat -c %g /dev/kvm)")
  accelerate=(-accel kvm -cpu host)
fi
share() { echo "local,path=$2,mount_tag=$1,security_model=none,multidevs=remap,id=$1$3"; }
timeout "${NIMBLE_HYPRLAND_LIMIT:-1500}" docker run --rm --init --user "$(id -u):$(id -g)" ${kvm[@]+"${kvm[@]}"} \
  --volume "$tree:$tree" --volume "$job:/job" "$image" \
  qemu-system-x86_64 -M q35 "${accelerate[@]}" -smp "$(nproc)" -m 5G -no-reboot \
  -display none -vga none -device virtio-gpu-pci,xres=1280,yres=800 \
  -device virtio-keyboard-pci -device virtio-mouse-pci -serial stdio -monitor none \
  -kernel /vmlinuz -initrd /initrd.img \
  -append "root=/dev/vda rw quiet console=ttyS0 init=/nimble-init panic=-1" \
  -drive file=/disk.img,format=raw,if=virtio,cache=unsafe,snapshot=on \
  -virtfs "$(share job /job '')" \
  -virtfs "$(share tree "$tree" ,readonly=on)" \
  -virtfs "$(share report "$tree/.playwright-mcp" '')" 2> "$job/qemu" || { cat "$job/qemu" >&2; exit 1; }
[ -f "$job/exit" ] || { echo "The virtual machine stopped before the suite finished." >&2; exit 1; }
exit "$(cat "$job/exit")"
