#!/usr/bin/env bash
# Pre-fills the Tauri bundler's tool cache with verified AppImage tools.
# The bundler writes whatever its download returns, even a CDN error page,
# and packs it into the AppImage; a cached file is never downloaded again.
set -euo pipefail

CACHE="${XDG_CACHE_HOME:-$HOME/.cache}/tauri"
BASE="https://github.com/tauri-apps/binary-releases/releases/download"

is_elf() { [ "$(head -c 4 "$1" | od -An -tx1 | tr -d ' \n')" = "7f454c46" ]; }

fetch() {
  local url="$1" dest="$2" sha="$3"
  mkdir -p "$(dirname "$dest")"
  curl --fail --location --silent --show-error --retry 5 --retry-all-errors -o "$dest.part" "$url"
  if ! is_elf "$dest.part"; then
    echo "::error::$url lieferte kein Programm:" >&2
    head -c 300 "$dest.part" >&2
    rm -f "$dest.part"
    exit 1
  fi
  if [ -n "$sha" ] && ! echo "$sha  $dest.part" | sha256sum --check --status; then
    echo "::error::Prüfsumme stimmt nicht: $url" >&2
    rm -f "$dest.part"
    exit 1
  fi
  chmod +x "$dest.part"
  mv "$dest.part" "$dest"
  echo "ok  $dest"
}

# Pinned to tauri-cli 2.13 (linuxdeploy commit 07333c6); update both hashes with the CLI.
fetch "$BASE/apprun-old/AppRun-x86_64" \
  "$CACHE/AppRun-x86_64" \
  f30140a43a0a59e46db21bdefdf749b9e9f2c6946e92afabbacf98b8ae73fb4f
fetch "$BASE/linuxdeploy-07333c6/linuxdeploy-x86_64.AppImage" \
  "$CACHE/linuxdeploy-07333c6-x86_64/linuxdeploy-07333c6-x86_64.AppImage" \
  36a2d7e274d12e1050d0e9ecfe11d339ed54720b2bec464c286d53f8b07f5c62
# Upstream only publishes a rolling "continuous" build, so no hash to pin.
fetch "https://github.com/linuxdeploy/linuxdeploy-plugin-appimage/releases/download/continuous/linuxdeploy-plugin-appimage-x86_64.AppImage" \
  "$CACHE/linuxdeploy-plugin-appimage-x86_64/linuxdeploy-plugin-appimage.AppImage" \
  ""
