#!/usr/bin/env bash
set -euo pipefail

# Release flow (Apple Silicon path):
#   1. Bump the version with build/bump.sh. Commit and push.
#   2. Run build/release.sh from the repo root. It builds the aarch64 app and
#      DMG, notarizes and staples it, and creates or updates the GitHub release
#      tagged with the package.json version.
#   3. Run build/release-intel.sh to add the x86_64 assets to the same release.

source "$(dirname "${BASH_SOURCE[0]}")/release-common.sh"

banner "Release  v${RELEASE_VERSION}  (aarch64 / Apple Silicon)"

RELEASE_TITLE="${RELEASE_TITLE:-Esploro $RELEASE_VERSION}"
if [[ -z "${RELEASE_NOTES:-}" ]]; then
  PREVIOUS_RELEASE_TAG=$(gh release list --repo "$GH_REPO" --limit 20 --exclude-drafts \
    --json tagName --jq "[.[] | select(.tagName != \"$RELEASE_TAG\")] | .[0].tagName // \"\"")
  if [[ -n "$PREVIOUS_RELEASE_TAG" ]]; then
    RELEASE_NOTES="**Full Changelog**: https://github.com/$GH_REPO/compare/$PREVIOUS_RELEASE_TAG...$RELEASE_TAG"
  else
    RELEASE_NOTES="Release $RELEASE_TAG"
  fi
fi

RESUME_AFTER_STAPLING=false
case "${1:-}" in
  "") ;;
  --resume-after-stapling) RESUME_AFTER_STAPLING=true ;;
  *) err "Usage: $0 [--resume-after-stapling]"; exit 1 ;;
esac
[[ $# -le 1 ]] || { err "Usage: $0 [--resume-after-stapling]"; exit 1; }

DMG="dist/Esploro_${RELEASE_VERSION}_aarch64.dmg"
if [[ "$RESUME_AFTER_STAPLING" == false ]]; then
  step "Building (aarch64)..."
  NOTARIZE=1 TARGET=aarch64-apple-darwin SIGN_IDENTITY="$APPLE_SIGNING_IDENTITY" bash build/mac-app.sh
  [[ -d dist/Esploro.app ]] || { err "dist/Esploro.app not found"; exit 1; }
  rm -f "$DMG"
  hdiutil create -volname "Esploro" -srcfolder dist/Esploro.app -ov -format UDZO "$DMG" >/dev/null
  step "Signing $(basename "$DMG")..."
  codesign --force --timestamp --sign "$APPLE_SIGNING_IDENTITY" "$DMG"
  codesign --verify --verbose=2 "$DMG"
  ok "Built ${_c_dim}$DMG${_c_reset}"
  notarize_dmg "$DMG"
else
  [[ -f "$DMG" ]] || { err "DMG not found: $DMG"; exit 1; }
  step "Validating existing stapled DMG..."
  xcrun stapler validate "$DMG"
  spctl --assess --type open --context context:primary-signature "$DMG"
fi

step "Packaging updater assets..."
RUN_ZIP="dist/Esploro-arm64.zip"
rm -f "$RUN_ZIP"
ditto -c -k --keepParent dist/Esploro.app "$RUN_ZIP"
APP_TAR="dist/Esploro.app.tar.gz"
rm -f "$APP_TAR" "$APP_TAR.sig"
tar -czf "$APP_TAR" -C dist Esploro.app
sign_tauri_asset "$APP_TAR"
LATEST_JSON="dist/latest.json"
APP_TAR_SIG="$APP_TAR.sig" LATEST_JSON="$LATEST_JSON" \
  RELEASE_VERSION="$RELEASE_VERSION" RELEASE_TAG="$RELEASE_TAG" GH_REPO="$GH_REPO" node -e '
const fs = require("fs");
const sig = fs.readFileSync(process.env.APP_TAR_SIG, "utf8").trim();
const manifest = {
  version: process.env.RELEASE_VERSION,
  notes: "",
  pub_date: new Date().toISOString(),
  platforms: {
    "darwin-aarch64": {
      signature: sig,
      url: `https://github.com/${process.env.GH_REPO}/releases/download/${process.env.RELEASE_TAG}/Esploro.app.tar.gz`,
    },
  },
};
fs.writeFileSync(process.env.LATEST_JSON, JSON.stringify(manifest, null, 2) + "\n");
'
ok "Built ${_c_dim}$RUN_ZIP${_c_reset}, ${_c_dim}$APP_TAR${_c_reset}, ${_c_dim}$LATEST_JSON${_c_reset}"

step "Uploading release assets..."
if gh release view "$RELEASE_TAG" --repo "$GH_REPO" >/dev/null 2>&1; then
  info "Existing release $RELEASE_TAG found — clobbering aarch64 assets."
  gh release upload "$RELEASE_TAG" "$DMG" "$RUN_ZIP" "$APP_TAR" "$LATEST_JSON" --repo "$GH_REPO" --clobber
else
  info "Creating new release $RELEASE_TAG."
  gh release create "$RELEASE_TAG" "$DMG" "$RUN_ZIP" "$APP_TAR" "$LATEST_JSON" \
    --repo "$GH_REPO" \
    --target "$(git rev-parse HEAD)" \
    --title "$RELEASE_TITLE" \
    --notes "$RELEASE_NOTES" \
    --latest
fi

ok "Release ${_c_bold}$RELEASE_TAG${_c_reset} (aarch64) published"
info "Next: build/release-intel.sh to add the x86_64 assets."
