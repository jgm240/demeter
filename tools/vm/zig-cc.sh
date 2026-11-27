#!/bin/sh
# Linker wrapper so cargo can cross-link for aarch64 Linux with `zig` (no GCC cross toolchain needed).
# rustc passes a few GNU-ld-only flags that zig's linker rejects; drop them here.
n=$#
while [ "$n" -gt 0 ]; do
  a="$1"; shift; n=$((n - 1))
  case "$a" in
    -Wl,--fix-cortex-a53-843419) ;;
    *) set -- "$@" "$a" ;;
  esac
done
exec zig cc -target aarch64-linux-musl "$@"
