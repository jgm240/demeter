# Sourced by login shells on cultivarOS.
if [ -x /opt/homebrew/bin/brew ]; then
  eval "$(/opt/homebrew/bin/brew shellenv)"
fi
# cultivarOS-aware: bundles installed by cask-like tools land here too.
export CULTIVAROS_APP_DIRS="/Applications:$HOME/Applications"
