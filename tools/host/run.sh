#!/bin/sh
# Build and open cultivar in a macOS window. Extra arguments go to cultivar-host
# (e.g. --size 1440x900, --no-pins, --pin "/Applications/Foo.app", --snapshot out.png).
set -eu
root="$(cd "$(dirname "$0")/../.." && pwd)"
sh "$root/tools/host/build.sh"
exec "$root/build/host/cultivar-host" --apps "$root/apps" "$@"
