# diomedes preview VM (QEMU)

A QEMU virtual machine that boots a small **Linux** guest whose only job is to run diomedes
and the DiomedesOS apps. It is a way to *see and use the desktop today*.

**It is not the installed DiomedesOS system.** This VM boots a minimal Linux (Alpine's `linux-virt`
kernel, for a quick download) straight into the desktop and apps; there is no Debian userland in
it. To try the real thing, build the live ISO (`tools/build-iso.sh`) and boot it in any VM.

## How it works

`diomedes-vm` (a static musl binary built from this repo) is PID 1 inside an initramfs. It mounts
proc/sys/devtmpfs, loads the kernel modules in `/modules.list` (virtio GPU, input, evdev),
then renders diomedes into `/dev/fb0` and reads `/dev/input/event*`. The kernel and modules come
from Alpine's `linux-virt` package; the initramfs is assembled by `tools/vm/build_vm.py`
(hand-written cpio, no root needed). QEMU uses HVF, so it runs at near-native speed on Apple Silicon.

## Build and run

```bash
tools/vm/build.sh --download   # first time; fetches the two downloads below
tools/vm/run-qemu.sh           # opens the QEMU window
```

Downloads (only with `--download`): Rust std for `aarch64-unknown-linux-musl` (~31 MB, from
static.rust-lang.org via rustup) and `linux-virt-6.18.65-r0.apk` (from dl-cdn.alpinelinux.org).
The apk's SHA-256 is pinned on first use (`build/vm/*.sha256`); later builds fail if it changes.
Cross-linking uses `zig` (`tools/vm/zig-cc.sh`).

## Known limits

- Software rendering only; no GPU acceleration. US keyboard layout. Clock is UTC.
- Only the built-in DiomedesOS apps run here.
- Needs `hvf`; on other hosts drop `-accel hvf -cpu host` for `-cpu cortex-a72` (slow).
