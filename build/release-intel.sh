#!/usr/bin/env bash
set -euo pipefail

# Builds the x86_64 (Intel) app and DMG and adds it to the existing GitHub release.
# Run this AFTER build/release.sh has created the release for the aarch64 build.

source "$(dirname "${BASH_SOURCE[0]}")/release-common.sh"

banner "Release  v${RELEASE_VERSION}  (x86_64 / Intel)"

if ! gh release view "$RELEASE_TAG" --repo "$GH_REPO" >/dev/null 2>&1; then
  err "GitHub release '$RELEASE_TAG' not found on $GH_REPO."
  info "Run build/release.sh first."
  exit 1
fi

step "Building (x86_64-apple-darwin)..."
TARGET=x86_64-apple-darwin SIGN_IDENTITY="$APPLE_SIGNING_IDENTITY" bash build/mac-app.sh
[[ -d dist/Esploro.app ]] || { err "dist/Esploro.app not found"; exit 1; }
DMG="dist/Esploro_${RELEASE_VERSION}_x64.dmg"
rm -f "$DMG"
hdiutil create -volname "Esploro" -srcfolder dist/Esploro.app -ov -format UDZO "$DMG" >/dev/null
ok "Built ${_c_dim}$DMG${_c_reset}"
notarize_dmg "$DMG"

step "Uploading Intel assets..."
gh release upload "$RELEASE_TAG" "$DMG" --repo "$GH_REPO" --clobber

ok "Release ${_c_bold}$RELEASE_TAG${_c_reset} (x86_64) published"
info "Both architectures are now on the release."
