#!/bin/sh
# Build the cultivar preview VM's boot files into build/vm/.
#
# Needs two downloads, which this script only performs if you pass --download:
#   1. Rust std for aarch64-unknown-linux-musl   (rustup, static.rust-lang.org, ~31 MB)
#   2. Alpine's linux-virt apk (kernel + modules) (dl-cdn.alpinelinux.org)
set -eu
# Terminals often lack the Rust/Homebrew directories on PATH; add the usual places.
PATH="$HOME/.cargo/bin:/opt/homebrew/bin:/usr/local/bin:$PATH"; export PATH
command -v cargo >/dev/null 2>&1 || { echo "cargo not found: install Rust from https://rustup.rs, then re-run." >&2; exit 1; }
root="$(cd "$(dirname "$0")/../.." && pwd)"
vm="$root/build/vm"
target=aarch64-unknown-linux-musl
apk_name="${CULTIVAROS_VM_APK:-linux-virt-6.18.65-r0.apk}"
apk_url="https://dl-cdn.alpinelinux.org/alpine/latest-stable/main/aarch64/$apk_name"
download=0; [ "${1:-}" = "--download" ] && download=1
mkdir -p "$vm/dl"

if ! rustup target list --installed | grep -qx "$target"; then
  [ $download = 1 ] || { echo "missing Rust target $target; re-run with --download (or: rustup target add $target)" >&2; exit 1; }
  rustup target add "$target"
fi
if [ ! -f "$vm/dl/$apk_name" ]; then
  [ $download = 1 ] || { echo "missing $apk_name; re-run with --download" >&2; exit 1; }
  curl -fL --retry 2 -o "$vm/dl/$apk_name.part" "$apk_url" && mv "$vm/dl/$apk_name.part" "$vm/dl/$apk_name"
fi

(cd "$root/de" && cargo build --release --target "$target" -p cultivar --bin cultivar-vm)
python3 "$root/tools/vm/build_vm.py" --apk "$vm/dl/$apk_name" \
  --cultivar-vm "$root/de/target/$target/release/cultivar-vm" --apps "$root/apps" --out "$vm"
echo "ready: run tools/vm/run-qemu.sh"
