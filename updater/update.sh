#!/bin/sh
# DiomedesOS updater launcher. Arguments are forwarded, e.g.:  ./update.sh login   ./update.sh update
set -eu
here="$(cd "$(dirname "$0")" && pwd)"
exec /usr/bin/python3 "$here/diomedes_updater" "$@"
