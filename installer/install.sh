#!/bin/sh
# DemeterOS installer launcher. Arguments are forwarded, e.g.:  sudo ./install.sh --disk /dev/sda --execute
set -eu
here="$(cd "$(dirname "$0")" && pwd)"
if [ "$(uname -s)" != "Linux" ]; then
  echo "The DemeterOS installer runs from the DemeterOS live system (Linux). Use --simulate to try it." >&2
  case " $* " in *" --simulate "*) ;; *) exit 2 ;; esac
fi
exec python3 "$here/demeter_installer" "$@"
