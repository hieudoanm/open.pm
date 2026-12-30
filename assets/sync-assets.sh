#!/usr/bin/env bash
# Sync generated brand assets into the application and landing site.
# Usage: assets/sync-assets.sh

set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BRANDING_SVG="$REPO_ROOT/assets/branding/svg"
BRANDING_PNG="$REPO_ROOT/assets/branding/png"
APP_PUBLIC="$REPO_ROOT/packages/apps/cross/tauri/public"
LANDING_PUBLIC="$REPO_ROOT/packages/landing/public"
LANDING_APP="$REPO_ROOT/packages/landing/src/app"

for file in \
  "$BRANDING_SVG/logo.svg" \
  "$BRANDING_SVG/favicon.svg" \
  "$BRANDING_PNG/logo-192.png" \
  "$BRANDING_PNG/logo-512.png" \
  "$BRANDING_PNG/favicon-64.png" \
  "$BRANDING_PNG/og.png"; do
  if [ ! -s "$file" ]; then
    echo "missing generated asset: $file" >&2
    echo "run assets/svg-to-png.sh first" >&2
    exit 1
  fi
done

mkdir -p "$APP_PUBLIC" "$LANDING_PUBLIC"

cp "$BRANDING_SVG/logo.svg" "$APP_PUBLIC/logo.svg"
cp "$BRANDING_SVG/favicon.svg" "$APP_PUBLIC/icon.svg"
cp "$BRANDING_PNG/logo-192.png" "$APP_PUBLIC/icon-192.png"
cp "$BRANDING_PNG/logo-512.png" "$APP_PUBLIC/icon-512.png"
cp "$BRANDING_PNG/og.png" "$APP_PUBLIC/og.png"

cp "$BRANDING_SVG/logo.svg" "$LANDING_PUBLIC/logo.svg"
cp "$BRANDING_SVG/favicon.svg" "$LANDING_APP/icon.svg"
cp "$BRANDING_PNG/logo-192.png" "$LANDING_PUBLIC/icon-192.png"
cp "$BRANDING_PNG/logo-512.png" "$LANDING_PUBLIC/icon-512.png"
cp "$BRANDING_PNG/og.png" "$LANDING_PUBLIC/og.png"

if command -v magick >/dev/null 2>&1; then
  magick "$BRANDING_PNG/favicon-64.png" -strip \
    -define icon:auto-resize=64,32,16 "$APP_PUBLIC/favicon.ico"
  magick "$BRANDING_PNG/favicon-64.png" -strip \
    -define icon:auto-resize=64,32,16 "$LANDING_PUBLIC/favicon.ico"
  magick "$BRANDING_PNG/logo-512.png" -resize 180x180 -strip \
    "$APP_PUBLIC/apple-touch-icon.png"
  magick "$BRANDING_PNG/logo-512.png" -resize 180x180 -strip \
    "$LANDING_PUBLIC/apple-touch-icon.png"
  echo "rendered favicon.ico and apple-touch-icon.png"
else
  echo "note: 'magick' not found — favicon.ico and apple-touch-icon.png not synced" >&2
fi

echo "synced brand assets into packages/apps/cross/tauri and packages/landing"
