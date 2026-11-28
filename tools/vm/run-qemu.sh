#!/bin/sh
# Boot the demeter preview VM (Linux guest + demeter desktop) in QEMU.
#   tools/vm/run-qemu.sh            window (cocoa), serial log on this terminal
#   DEMETER_VM_DISPLAY=none DEMETER_VM_SERIAL=file:build/vm/serial.log tools/vm/run-qemu.sh   headless
set -eu
root="$(cd "$(dirname "$0")/../.." && pwd)"
vm="$root/build/vm"
[ -f "$vm/Image" ] && [ -f "$vm/initramfs.cpio.gz" ] || { echo "run tools/vm/build.sh first" >&2; exit 1; }
exec qemu-system-aarch64 -name "DemeterOS (demeter preview)" \
  -M virt -accel hvf -cpu host -smp 4 -m "${DEMETER_VM_MEM:-1024}" \
  -kernel "$vm/Image" -initrd "$vm/initramfs.cpio.gz" \
  -append "console=ttyAMA0 rdinit=/init loglevel=4" \
  -device virtio-gpu-pci,xres=1280,yres=800 -device virtio-keyboard-pci -device virtio-tablet-pci \
  -display "${DEMETER_VM_DISPLAY:-cocoa}" -serial "${DEMETER_VM_SERIAL:-stdio}" \
  ${DEMETER_VM_EXTRA:-}
