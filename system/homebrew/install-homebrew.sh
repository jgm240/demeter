#!/bin/sh
# Install Homebrew (official installer) on cultivarOS, then apply the cultivarOS Brewfile.
# The installer is downloaded to a file first and its SHA-256 is printed, never piped to sh.
# Set CULTIVAROS_BREW_INSTALL_SHA256 to pin it; the script refuses to run on a mismatch.
set -eu
URL="https://raw.githubusercontent.com/Homebrew/install/HEAD/install.sh"
BREW=/opt/homebrew/bin/brew
HERE="$(cd "$(dirname "$0")" && pwd)"

if [ ! -x "$BREW" ]; then
  tmp="$(mktemp -d)"; trap 'rm -rf "$tmp"' EXIT
  curl -fsSL "$URL" -o "$tmp/install.sh"
  sum="$(shasum -a 256 "$tmp/install.sh" | cut -d' ' -f1)"
  echo "Homebrew installer sha256: $sum"
  if [ -n "${CULTIVAROS_BREW_INSTALL_SHA256:-}" ] && [ "$sum" != "$CULTIVAROS_BREW_INSTALL_SHA256" ]; then
    echo "checksum mismatch, aborting" >&2; exit 1
  fi
  NONINTERACTIVE=1 /bin/bash "$tmp/install.sh"
fi

# Put brew on PATH for all login shells.
if [ -w /etc/zprofile ] || [ "$(id -u)" = 0 ]; then
  grep -q 'cultivaros-brew' /etc/zprofile 2>/dev/null || \
    echo '[ -f /usr/share/cultivaros/brew-shellenv.sh ] && . /usr/share/cultivaros/brew-shellenv.sh # cultivaros-brew' >> /etc/zprofile
fi

[ -f "$HERE/Brewfile" ] && "$BREW" bundle --file="$HERE/Brewfile" || true
