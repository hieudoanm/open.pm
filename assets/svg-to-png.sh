#!/usr/bin/env bash
# Render canonical branding SVG masters into committed PNG assets.
# Usage: assets/svg-to-png.sh

set -euo pipefail

ASSETS_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
cd "$ASSETS_DIR"

command -v rsvg-convert >/dev/null 2>&1 || {
  echo "rsvg-convert is required but not installed" >&2
  echo "  macOS:  brew install librsvg" >&2
  echo "  Debian: sudo apt-get install librsvg2-bin" >&2
  echo "  Arch:   sudo pacman -S librsvg" >&2
  exit 1
}

mkdir -p branding/png

render() {
  local input="$1"
  local output="$2"
  local width="$3"

  if [ ! -s "$input" ]; then
    echo "missing or empty SVG master: $input" >&2
    exit 1
  fi

  rsvg-convert --width "$width" --keep-aspect-ratio "$input" --output "$output"
  echo "rendered $input -> $output"
}

render branding/svg/logo.svg branding/png/logo-192.png 192
render branding/svg/logo.svg branding/png/logo-512.png 512
render branding/svg/logo.svg branding/png/logo-1024.png 1024
render branding/svg/favicon.svg branding/png/favicon-64.png 64
render branding/svg/og.svg branding/png/og.png 1200
render branding/svg/square.svg branding/png/square.png 1080
