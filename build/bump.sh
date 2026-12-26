#!/usr/bin/env bash
set -euo pipefail

# Bumps the project version in every release source:
#   - package.json + package-lock.json
#   - crates/esploro-app/Cargo.toml + crates/esploro-core/Cargo.toml
#   - Cargo.lock
# Usage: ./build/bump.sh 0.7.0
#
# After running, review the diff, commit, push, then run build/release.sh.

cd "$(dirname "${BASH_SOURCE[0]}")/.."

CURRENT=$(node -e 'process.stdout.write(require("./package.json").version)')
VERSION="${1:-}"
if [[ -z "$VERSION" ]]; then
  echo "Usage: $0 <version>   (current: $CURRENT)" >&2
  exit 1
fi
if [[ ! "$VERSION" =~ ^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.-]+)?$ ]]; then
  echo "error: '$VERSION' doesn't look like a semver (e.g. 0.7.0 or 0.7.0-rc.1)." >&2
  exit 1
fi

echo "==> $CURRENT -> $VERSION"

npm version "$VERSION" --no-git-tag-version --allow-same-version >/dev/null

for manifest in crates/esploro-app/Cargo.toml crates/esploro-core/Cargo.toml; do
  VERSION="$VERSION" perl -i -pe '
    if (/^\[package\]/.../^\[/) {
      s/^version\s*=\s*"[^"]*"/version = "$ENV{VERSION}"/;
    }
  ' "$manifest"
done

VERSION="$VERSION" perl -i -0pe '
  s/(name = "esploro-(?:app|core)"\nversion = ")[^"]*"/$1$ENV{VERSION}"/g
' Cargo.lock

echo
git diff --stat package.json package-lock.json \
  crates/esploro-app/Cargo.toml crates/esploro-core/Cargo.toml Cargo.lock 2>/dev/null || true
echo
echo "Review the diff, commit, push, then run build/release.sh"
