#!/usr/bin/env bash
# Render the share image, website/assets/og-card.png (1200 x 630), from
# tools/site/og-card.html with the spectrum figure the site build drew.
# Needs a Chromium-family browser (Edge or Chrome); run it after
# tools/site/finish_site.sh, and only when the card should change -- the
# PNG is committed, so the regular build does not need a browser.
#
# Usage:  bash tools/site/make_og_card.sh [path-to-browser]
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/../.." || exit 1
ROOT="$PWD"
BROWSER="${1:-}"
if [ -z "$BROWSER" ]; then
  for b in "/c/Program Files (x86)/Microsoft/Edge/Application/msedge.exe" \
           "/c/Program Files/Google/Chrome/Application/chrome.exe" \
           "$(command -v chromium 2>/dev/null || true)" "$(command -v google-chrome 2>/dev/null || true)"; do
    if [ -n "$b" ] && [ -x "$b" ]; then BROWSER="$b"; break; fi
  done
fi
[ -n "$BROWSER" ] || { echo "no Chromium-family browser found; pass its path"; exit 1; }
[ -f .site-run/spectrum.svg ] || { echo "run tools/site/finish_site.sh first"; exit 1; }

WORK="$ROOT/.site-run/og"
mkdir -p "$WORK"
# Splice the figure into the card.
awk -v fig="$ROOT/.site-run/spectrum.svg" '
  /<!--figure-->/ { while ((getline line < fig) > 0) print line; next } { print }
' tools/site/og-card.html > "$WORK/card.html"

url="file://$WORK/card.html"
case "$WORK" in /[a-zA-Z]/*) url="file:///$(printf '%s' "$WORK" | sed -E 's|^/([a-zA-Z])/|\1:/|')/card.html" ;; esac
"$BROWSER" --headless=new --disable-gpu --hide-scrollbars --user-data-dir="$WORK/profile" \
  --virtual-time-budget=5000 --window-size=1200,630 \
  --screenshot="$WORK/og-card.png" "$url" 2>/dev/null || true
[ -s "$WORK/og-card.png" ] || { echo "the browser wrote no image"; exit 1; }
cp "$WORK/og-card.png" website/assets/og-card.png
echo "wrote website/assets/og-card.png"
