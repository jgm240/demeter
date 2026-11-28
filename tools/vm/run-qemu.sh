#!/bin/sh
# Boot the diomedes preview VM (Linux guest + diomedes desktop) in QEMU.
#   tools/vm/run-qemu.sh            window (cocoa), serial log on this terminal
#   DIOMEDES_VM_DISPLAY=none DIOMEDES_VM_SERIAL=file:build/vm/serial.log tools/vm/run-qemu.sh   headless
set -eu
root="$(cd "$(dirname "$0")/../.." && pwd)"
vm="$root/build/vm"
[ -f "$vm/Image" ] && [ -f "$vm/initramfs.cpio.gz" ] || { echo "run tools/vm/build.sh first" >&2; exit 1; }
exec qemu-system-aarch64 -name "DiomedesOS (diomedes preview)" \
  -M virt -accel hvf -cpu host -smp 4 -m "${DIOMEDES_VM_MEM:-1024}" \
  -kernel "$vm/Image" -initrd "$vm/initramfs.cpio.gz" \
  -append "console=ttyAMA0 rdinit=/init loglevel=4" \
  -device virtio-gpu-pci,xres=1280,yres=800 -device virtio-keyboard-pci -device virtio-tablet-pci \
  -display "${DIOMEDES_VM_DISPLAY:-cocoa}" -serial "${DIOMEDES_VM_SERIAL:-stdio}" \
  ${DIOMEDES_VM_EXTRA:-}
