#!/bin/sh
# Build the macOS window app for diomedes -> build/host/diomedes-host. Needs cargo and swiftc.
set -eu
# Terminals often lack the Rust/Homebrew directories on PATH; add the usual places.
PATH="$HOME/.cargo/bin:/opt/homebrew/bin:/usr/local/bin:$PATH"; export PATH
command -v cargo >/dev/null 2>&1 || { echo "cargo not found: install Rust from https://rustup.rs, then re-run." >&2; exit 1; }
root="$(cd "$(dirname "$0")/../.." && pwd)"
(cd "$root/de" && cargo build --release -p diomedes-host)
mkdir -p "$root/build/host"
swiftc -O -swift-version 5 \
  -import-objc-header "$root/de/crates/host/include/diomedes.h" \
  "$root/host/macos/main.swift" "$root/de/target/release/libdiomedes_host.a" \
  -framework AppKit -o "$root/build/host/diomedes-host"
echo "built build/host/diomedes-host"
