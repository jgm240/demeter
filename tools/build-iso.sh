#!/bin/sh
# Build the DiomedesOS live/installer ISO. Needs a Debian (or Ubuntu) machine with: live-build,
# debhelper, cargo, rustc, and root. UNVERIFIED: not yet run end to end; expect to fix small things.
#   sudo tools/build-iso.sh            # amd64
#   DIOMEDES_ARCH=arm64 sudo -E tools/build-iso.sh
set -eu
root="$(cd "$(dirname "$0")/.." && pwd)"
[ "$(uname -s)" = "Linux" ] || { echo "Run this on Debian/Ubuntu (a container works: docker run --privileged -v \"\$PWD\":/src debian:trixie)." >&2; exit 2; }
[ "$(id -u)" = "0" ] || { echo "Run as root (sudo): live-build needs it." >&2; exit 2; }
for t in lb dpkg-buildpackage cargo; do command -v "$t" >/dev/null || { echo "missing tool: $t (apt install live-build debhelper cargo)" >&2; exit 1; }; done
work="$(mktemp -d)"; trap 'rm -rf "$work"' EXIT
echo "== building the DiomedesOS packages"
(cd "$root" && dpkg-buildpackage -us -uc -b)
mkdir -p "$work/lb"
cp -a "$root/packaging/live-build/." "$work/lb/"
mkdir -p "$work/lb/config/packages.chroot" "$work/lb/config/includes.binary/diomedes/debs"
cp "$root"/../diomedes-*.deb "$work/lb/config/packages.chroot/"
cp "$root"/../diomedes-*.deb "$work/lb/config/includes.binary/diomedes/debs/"
cp -a "$root/installer" "$work/lb/config/includes.binary/diomedes/installer"
echo "== building the ISO"
(cd "$work/lb" && lb config && lb build)
mkdir -p "$root/dist"
cp "$work"/lb/*.iso "$root/dist/" && ls -l "$root"/dist/*.iso
