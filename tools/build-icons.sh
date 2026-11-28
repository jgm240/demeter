#!/bin/sh
# Render DiomedesOS's icons, build .icns files, and install them into apps/*.app.
# Needs: cargo, iconutil (macOS), python3. Safe to re-run.
set -eu
# Terminals often lack the Rust/Homebrew directories on PATH; add the usual places.
PATH="$HOME/.cargo/bin:/opt/homebrew/bin:/usr/local/bin:$PATH"; export PATH
command -v cargo >/dev/null 2>&1 || { echo "cargo not found: install Rust from https://rustup.rs, then re-run." >&2; exit 1; }
root="$(cd "$(dirname "$0")/.." && pwd)"
out="$root/build/icons"
(cd "$root/de" && cargo run --quiet --release -p diomedes --bin diomedes -- --icons "$out" >/dev/null)
mkdir -p "$root/branding"
# the whole logo set (PNG, SVG, ICO) goes into branding/; the per-app iconsets stay in build/
for f in "$out"/*.png "$out"/*.svg "$out"/*.ico; do cp "$f" "$root/branding/"; done
for app in "$root"/apps/*.app; do
  id="$(basename "$app" .app | tr 'A-Z' 'a-z')"
  if [ ! -d "$out/$id.iconset" ]; then echo "no icon for $id, skipping"; continue; fi
  iconutil -c icns "$out/$id.iconset" -o "$out/$id.icns"
  python3 "$root/tools/oapp.py" icon "$app" "$out/$id.icns"
done
