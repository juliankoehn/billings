#!/usr/bin/env bash
# Generates sample e-invoices and validates them with the official KoSIT validator
# (XRechnung 3.0 configuration) and Mustang (PDF/A-3 + embedded Factur-X).
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
TOOLS="${EINVOICE_TOOLS:-$ROOT/.superpowers/validators}"
OUT="$ROOT/target/einvoice"
KOSIT_VERSION="v1.6.3"
XR_CONFIG="v2026-08-31"
MUSTANG="core-2.26.0"

mkdir -p "$TOOLS" "$OUT"
cd "$TOOLS"
[ -f validator-1.6.3-standalone.jar ] || gh release download "$KOSIT_VERSION" -R itplr-kosit/validator -p "validator-*-standalone.jar"
if [ ! -f xr/scenarios.xml ]; then
  gh release download "$XR_CONFIG" -R itplr-kosit/validator-configuration-xrechnung -p "*.zip" --clobber
  mkdir -p xr && unzip -oq xrechnung-*.zip -d xr
fi
[ -f Mustang-CLI-2.26.0.jar ] || gh release download "$MUSTANG" -R ZUGFeRD/mustangproject -p "Mustang-CLI-*.jar"

cd "$ROOT"
rm -rf "$OUT" && mkdir -p "$OUT/report"
cargo test -q -p billings-core --test einvoice --test zugferd -- --ignored

java -jar "$TOOLS/validator-1.6.3-standalone.jar" -s "$TOOLS/xr/scenarios.xml" -r "$TOOLS/xr" -o "$OUT/report" "$OUT"/*.xml
if grep -l 'valid="false"' "$OUT"/report/*.xml; then
  echo "KoSIT: mindestens eine E-Rechnung wurde abgelehnt" >&2
  exit 1
fi

for pdf in "$OUT"/*.pdf; do
  java -jar "$TOOLS/Mustang-CLI-2.26.0.jar" --action validate --source "$pdf" --no-notices > "$pdf.validation.xml" 2>/dev/null || true
  if ! grep -q '<summary status="valid"' "$pdf.validation.xml" || grep -q 'status="invalid"' "$pdf.validation.xml"; then
    echo "Mustang: $pdf ist ungültig" >&2
    cat "$pdf.validation.xml" >&2
    exit 1
  fi
  echo "Mustang: $(basename "$pdf") gültig"
done
echo "Alle E-Rechnungen gültig."
