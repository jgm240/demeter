#!/bin/sh
# Shallow-clone the newest tag of each Darwin repo listed in darwin-sources.txt.
# Usage: system/fetch-darwin.sh <dest-dir>
set -eu
dest="${1:?usage: fetch-darwin.sh <dest-dir>}"
here="$(cd "$(dirname "$0")" && pwd)"
mkdir -p "$dest"
grep -v '^[[:space:]]*#' "$here/darwin-sources.txt" | grep -v '^[[:space:]]*$' | while read -r repo; do
  url="https://github.com/apple-oss-distributions/$repo.git"
  tag="$(git ls-remote --tags --refs "$url" | sed 's#.*refs/tags/##' | sort -V | tail -1)"
  [ -n "$tag" ] || { echo "no tags for $repo" >&2; continue; }
  echo "==> $repo @ $tag"
  [ -d "$dest/$repo" ] || git clone --quiet --depth 1 --branch "$tag" "$url" "$dest/$repo"
done
