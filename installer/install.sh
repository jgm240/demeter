#!/bin/sh
# cultivarOS bootstrap, modelled on Asahi's `curl | sh` installer.
# This copy runs from a local checkout. A hosted version would first download
# and checksum-verify a release tarball (set CULTIVAROS_INSTALLER_BASE) before running it.
# All arguments are forwarded, e.g.:  ./install.sh --simulate
set -eu
here="$(cd "$(dirname "$0")" && pwd)"
if [ "$(uname -s)" != "Darwin" ]; then
  echo "cultivarOS installs from macOS." >&2; exit 2
fi
exec /usr/bin/python3 "$here/cultivaros_installer" "$@"
