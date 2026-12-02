#!/usr/bin/env bash
# The last step of the website build: run the home page specimens, then
# give every page the shared head, header and footer, and write
# sitemap.xml, robots.txt, the search index and 404.html.
# See tools/site/finish_site.qu for what it does to a page.
#
# Usage:  bash tools/site/finish_site.sh
#         SITE_URL=https://example.org/ bash tools/site/finish_site.sh
#
#   SITE_URL    every absolute URL (canonical, sitemap, Open Graph) starts
#               with this; default https://qu.kallelay.com/
#   QU_RELEASE  the release the Download page links to; default: the
#               newest v* tag in the repository (by version)
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/../.." || exit 1
ROOT="$PWD"
QU="$ROOT/engine/target/release/qu.exe"
[ -x "$QU" ] || QU="$ROOT/engine/target/release/qu"
[ -x "$QU" ] || { echo "no engine build at engine/target/release/qu"; exit 1; }

SITE_URL="${SITE_URL:-https://qu.kallelay.com/}"
# The newest release tag by version, not by ancestry: releases are tagged on
# the public repository's history, which is a different commit graph from
# the private master this site is built from.
REL="${QU_RELEASE:-$(git tag --list 'v[0-9]*' --sort=-v:refname 2>/dev/null | head -1)}"
REL="${REL#v}"
[ -n "$REL" ] || { echo "no v* release tag in this repository -- set QU_RELEASE"; exit 1; }

# The specimens: real programs, run here, so the home page shows what the
# engine in this tree printed and drew.
WORK="$ROOT/.site-run"
mkdir -p "$WORK"
rm -f "$WORK"/*.out "$WORK"/*.svg "$WORK"/*.err "$WORK"/fig*.svg
for src in tools/site/specimens/*.qu; do
  name="$(basename "$src" .qu)"
  if ! (cd "$WORK" && timeout 120 "$QU" run "$ROOT/$src" --emit-figure fig.svg \
          < /dev/null > "$name.out" 2> "$name.err"); then
    echo "specimen $name failed:"; cat "$WORK/$name.err"; exit 1
  fi
  last=$(ls "$WORK"/fig*.svg 2>/dev/null | sort -V | tail -1)
  [ -n "$last" ] || { echo "specimen $name drew no figure"; exit 1; }
  # The engine's figure metadata is for its own tools, not for readers.
  sed -e 's|<metadata id="qu-figure">.*</metadata>||' "$last" > "$WORK/$name.svg"
  rm -f "$WORK"/fig*.svg
done

SITE_URL="$SITE_URL" QU_RELEASE="$REL" QU_SPECIMENS="$WORK" \
  "$QU" run tools/site/finish_site.qu < /dev/null
