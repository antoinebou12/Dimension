#!/usr/bin/env bash
# Full sequential rebuild of the website: clean demo output, then build all WASM demos.
# Run from repo root. Ensures no stale demo pages; website/ is repopulated from scratch.
set -e
cd "$(dirname "${BASH_SOURCE[0]}")/../.."
echo "Cleaning website demo dirs for full rebuild..."
while IFS= read -r demo; do
  case "$demo" in
    '' | '#'*) ;;
    neural) rm -rf website/neural/pkg ;; # index.html and embedding/ are committed there, not built
    *) rm -rf "website/$demo" ;;
  esac
done < <(tr -d '\r' < .github/website-demos.txt)
echo "Building unified website (all WASM demos)..."
just website-build
echo "Rebuild complete."
