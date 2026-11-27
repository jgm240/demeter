#!/bin/sh
# Boot the cultivar preview VM (Linux guest + cultivar desktop) in QEMU.
#   tools/vm/run-qemu.sh            window (cocoa), serial log on this terminal
#   CULTIVAROS_VM_DISPLAY=none CULTIVAROS_VM_SERIAL=file:build/vm/serial.log tools/vm/run-qemu.sh   headless
set -eu
root="$(cd "$(dirname "$0")/../.." && pwd)"
vm="$root/build/vm"
[ -f "$vm/Image" ] && [ -f "$vm/initramfs.cpio.gz" ] || { echo "run tools/vm/build.sh first" >&2; exit 1; }
exec qemu-system-aarch64 -name "cultivarOS (cultivar preview)" \
  -M virt -accel hvf -cpu host -smp 4 -m "${CULTIVAROS_VM_MEM:-1024}" \
  -kernel "$vm/Image" -initrd "$vm/initramfs.cpio.gz" \
  -append "console=ttyAMA0 rdinit=/init loglevel=4" \
  -device virtio-gpu-pci,xres=1280,yres=800 -device virtio-keyboard-pci -device virtio-tablet-pci \
  -display "${CULTIVAROS_VM_DISPLAY:-cocoa}" -serial "${CULTIVAROS_VM_SERIAL:-stdio}" \
  ${CULTIVAROS_VM_EXTRA:-}
