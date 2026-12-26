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
NOTARIZE=1 TARGET=x86_64-apple-darwin SIGN_IDENTITY="$APPLE_SIGNING_IDENTITY" bash build/mac-app.sh
[[ -d dist/Esploro.app ]] || { err "dist/Esploro.app not found"; exit 1; }
DMG="dist/Esploro_${RELEASE_VERSION}_x64.dmg"
rm -f "$DMG"
hdiutil create -volname "Esploro" -srcfolder dist/Esploro.app -ov -format UDZO "$DMG" >/dev/null
step "Signing $(basename "$DMG")..."
codesign --force --timestamp --sign "$APPLE_SIGNING_IDENTITY" "$DMG"
codesign --verify --verbose=2 "$DMG"
ok "Built ${_c_dim}$DMG${_c_reset}"
notarize_dmg "$DMG"

step "Packaging Intel updater assets..."
RUN_ZIP="dist/Esploro-x64.zip"
rm -f "$RUN_ZIP"
ditto -c -k --keepParent dist/Esploro.app "$RUN_ZIP"
APP_TAR="dist/Esploro-x86_64.app.tar.gz"
rm -f "$APP_TAR" "$APP_TAR.sig"
tar -czf "$APP_TAR" -C dist Esploro.app
sign_tauri_asset "$APP_TAR"
TMP=$(mktemp -d /tmp/esploro-release.XXXXXXXX)
trap 'rm -rf "$TMP"' EXIT
EXISTING_JSON="$TMP/latest.json"
gh release download "$RELEASE_TAG" --repo "$GH_REPO" --pattern latest.json --dir "$TMP" --clobber
APP_TAR_SIG="$APP_TAR.sig" LATEST_JSON="$EXISTING_JSON" \
  RELEASE_VERSION="$RELEASE_VERSION" RELEASE_TAG="$RELEASE_TAG" GH_REPO="$GH_REPO" node -e '
const fs = require("fs");
const sig = fs.readFileSync(process.env.APP_TAR_SIG, "utf8").trim();
const manifest = JSON.parse(fs.readFileSync(process.env.LATEST_JSON, "utf8"));
manifest.platforms = manifest.platforms || {};
manifest.platforms["darwin-x86_64"] = {
  signature: sig,
  url: `https://github.com/${process.env.GH_REPO}/releases/download/${process.env.RELEASE_TAG}/Esploro-x86_64.app.tar.gz`,
};
fs.writeFileSync(process.env.LATEST_JSON, JSON.stringify(manifest, null, 2) + "\n");
'
ok "Built ${_c_dim}$RUN_ZIP${_c_reset}, ${_c_dim}$APP_TAR${_c_reset}"

step "Uploading Intel assets..."
gh release upload "$RELEASE_TAG" "$DMG" "$RUN_ZIP" "$APP_TAR" "$EXISTING_JSON" --repo "$GH_REPO" --clobber

ok "Release ${_c_bold}$RELEASE_TAG${_c_reset} (x86_64) published"
info "Both architectures are now on the release."
