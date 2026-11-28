#!/bin/sh
# Build and open diomedes in a macOS window. Extra arguments go to diomedes-host
# (e.g. --size 1440x900, --no-pins, --pin "/Applications/Foo.app", --snapshot out.png).
set -eu
root="$(cd "$(dirname "$0")/../.." && pwd)"
sh "$root/tools/host/build.sh"
exec "$root/build/host/diomedes-host" --apps "$root/apps" "$@"
