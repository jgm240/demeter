#!/bin/sh
# cultivarOS installer, stage 2. Run from recoveryOS (Terminal) after selecting the
# cultivarOS volume in startup options. Mirrors Asahi's stage 2: lower the boot policy for
# this one volume only, then register the cultivarOS kernel as its boot object.
#
# UNVERIFIED: flags below must be checked against your recoveryOS (`csrutil`, `bputil -h`,
# `kmutil configure-boot -h`) on a spare machine before use.
set -eu
VOL="${1:-/Volumes/cultivarOS}"
KC="$VOL/System/Library/KernelCollections/cultivarOS.kc"

[ -d "$VOL" ] || { echo "volume not found: $VOL" >&2; exit 1; }
[ -f "$KC" ] || { echo "kernel collection missing: $KC" >&2; exit 1; }

echo "This lowers security for the cultivarOS volume ONLY (macOS stays Full Security)."
printf 'Type YES to continue: '; read -r ans; [ "$ans" = "YES" ] || exit 1

csrutil disable
csrutil authenticated-root disable
kmutil configure-boot -c "$KC" -C -v "$VOL"
echo "Done. Reboot; cultivarOS is now selectable in startup options."
