#!/bin/sh
# DiomedesOS installer launcher. Arguments are forwarded, e.g.:  sudo ./install.sh --disk /dev/sda --execute
set -eu
here="$(cd "$(dirname "$0")" && pwd)"
if [ "$(uname -s)" != "Linux" ]; then
  echo "The DiomedesOS installer runs from the DiomedesOS live system (Linux). Use --simulate to try it." >&2
  case " $* " in *" --simulate "*) ;; *) exit 2 ;; esac
fi
exec python3 "$here/diomedes_installer" "$@"
