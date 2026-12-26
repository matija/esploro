#!/usr/bin/env bash
set -euo pipefail

ASSETS=${1:?Usage: bash build/publish-release.sh <asset-directory>}
VERSION=$(node -p 'require("./package.json").version')
REPO=${GH_REPO:-matija/esploro}
TAG=${RELEASE_TAG:-$VERSION}
SHA=$(git rev-parse HEAD)

files=(
  "$ASSETS/Esploro_${VERSION}_aarch64.dmg"
  "$ASSETS/Esploro_${VERSION}_x64.dmg"
  "$ASSETS/Esploro-arm64.zip"
  "$ASSETS/Esploro-x64.zip"
  "$ASSETS/Esploro.app.tar.gz"
  "$ASSETS/Esploro-x86_64.app.tar.gz"
  "$ASSETS/latest.json"
)
for file in "${files[@]}"; do
  if [[ ! -s "$file" ]]; then
    echo "Missing release asset: $file" >&2
    exit 1
  fi
done

refs=$(gh api "repos/$REPO/git/matching-refs/tags/$TAG" --jq '.[].ref')
if grep -Fxq -- "refs/tags/$TAG" <<<"$refs"; then
  tagged_sha=$(gh api "repos/$REPO/commits/tags/$TAG" --jq .sha)
  if [[ "$tagged_sha" != "$SHA" ]]; then
    echo "Tag $TAG points to $tagged_sha, not $SHA." >&2
    exit 1
  fi
fi

notes=(--generate-notes)
if [[ -n "${RELEASE_NOTES:-}" ]]; then
  notes=(--notes "$RELEASE_NOTES")
fi
gh release create "$TAG" "${files[@]}" --repo "$REPO" --target "$SHA" \
  --title "${RELEASE_TITLE:-Esploro $VERSION}" "${notes[@]}" --latest
