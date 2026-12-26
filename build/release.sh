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
  TARGET=aarch64-apple-darwin SIGN_IDENTITY="$APPLE_SIGNING_IDENTITY" bash build/mac-app.sh
  [[ -d dist/Esploro.app ]] || { err "dist/Esploro.app not found"; exit 1; }
  rm -f "$DMG"
  hdiutil create -volname "Esploro" -srcfolder dist/Esploro.app -ov -format UDZO "$DMG" >/dev/null
  ok "Built ${_c_dim}$DMG${_c_reset}"
  notarize_dmg "$DMG"
else
  [[ -f "$DMG" ]] || { err "DMG not found: $DMG"; exit 1; }
  step "Validating existing stapled DMG..."
  xcrun stapler validate "$DMG"
  spctl --assess --type open --context context:primary-signature "$DMG"
fi

step "Uploading release assets..."
if gh release view "$RELEASE_TAG" --repo "$GH_REPO" >/dev/null 2>&1; then
  info "Existing release $RELEASE_TAG found — clobbering aarch64 assets."
  gh release upload "$RELEASE_TAG" "$DMG" --repo "$GH_REPO" --clobber
else
  info "Creating new release $RELEASE_TAG."
  gh release create "$RELEASE_TAG" "$DMG" \
    --repo "$GH_REPO" \
    --target "$(git rev-parse HEAD)" \
    --title "$RELEASE_TITLE" \
    --notes "$RELEASE_NOTES" \
    --latest
fi

ok "Release ${_c_bold}$RELEASE_TAG${_c_reset} (aarch64) published"
info "Next: build/release-intel.sh to add the x86_64 assets."
