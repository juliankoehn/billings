#!/usr/bin/env bash
# Unpacks a built AppImage and checks that its entry points are real programs.
set -euo pipefail

APPIMAGE="$(realpath "${1:?Pfad zur AppImage fehlt}")"
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT

is_elf() { [ "$(head -c 4 "$1" | od -An -tx1 | tr -d ' \n')" = "7f454c46" ]; }
fail() { echo "::error::$(basename "$APPIMAGE"): $*" >&2; exit 1; }

(cd "$WORK" && "$APPIMAGE" --appimage-extract >/dev/null)
ROOT="$WORK/squashfs-root"
[ -d "$ROOT" ] || fail "lässt sich nicht entpacken"

ENTRY="$ROOT/AppRun"
[ -e "$ROOT/AppRun.wrapped" ] && ENTRY="$ROOT/AppRun.wrapped"
[ -f "$ENTRY" ] || fail "$(basename "$ENTRY") fehlt"
if ! is_elf "$ENTRY"; then
  echo "Anfang von $(basename "$ENTRY"):" >&2
  head -c 300 "$ENTRY" >&2
  echo >&2
  fail "$(basename "$ENTRY") ist kein Programm"
fi

BIN="$(find "$ROOT/usr/bin" -maxdepth 1 -type f -name 'billings*' | head -n1)"
if [ -z "$BIN" ] || ! is_elf "$BIN"; then fail "App-Programm in usr/bin fehlt"; fi

echo "ok  $(basename "$APPIMAGE"): $(basename "$ENTRY") und $(basename "$BIN") sind Programme"
