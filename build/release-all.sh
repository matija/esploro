#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"
if [[ $# -ne 0 ]]; then
  echo "Usage: $0 (run build/bump.sh first to change the version)" >&2
  exit 1
fi
if ! git diff --quiet --ignore-submodules HEAD; then
  echo "Commit changes before releasing." >&2
  exit 1
fi
git fetch --quiet
if ! git merge-base --is-ancestor HEAD '@{upstream}'; then
  echo "Push the release commit before releasing." >&2
  exit 1
fi
node build/release-tap.mjs --check
node build/release-website.mjs --check

bash build/release-assets.sh dist/release
bash build/publish-release.sh dist/release
node build/release-tap.mjs
node build/release-website.mjs
