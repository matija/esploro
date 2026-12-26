#!/usr/bin/env bash
set -euo pipefail

ASSETS=${1:?Usage: bash build/release-assets.sh <output-directory>}
: "${APPLE_SIGNING_IDENTITY:?}" "${APPLE_API_KEY:?}" "${APPLE_API_KEY_PATH:?}" "${APPLE_API_ISSUER:?}"
expand_tilde() {
  case "$1" in
    "~/"*) printf '%s/%s' "$HOME" "${1#"~/"}" ;;
    *) printf '%s' "$1" ;;
  esac
}

TAURI_KEY_PATH=$(expand_tilde "${TAURI_SIGNING_PRIVATE_KEY_PATH:-$HOME/.tauri/esploro.key}")
APPLE_API_KEY_PATH=$(expand_tilde "$APPLE_API_KEY_PATH")
export APPLE_API_KEY_PATH
for key in "$APPLE_API_KEY_PATH" "$TAURI_KEY_PATH"; do
  if [[ ! -s "$key" ]]; then
    echo "Signing key not found or empty: $key" >&2
    exit 1
  fi
done
if ! security find-identity -v -p codesigning | grep -F -- "$APPLE_SIGNING_IDENTITY" >/dev/null; then
  echo "Signing identity not found in the Keychain: $APPLE_SIGNING_IDENTITY" >&2
  exit 1
fi

VERSION=$(node -p 'require("./package.json").version')
for crate in esploro-app esploro-core; do
  crate_version=$(awk -F '"' '/^version = / { print $2; exit }' "crates/$crate/Cargo.toml")
  if [[ "$crate_version" != "$VERSION" ]]; then
    echo "Version mismatch in $crate. Run build/bump.sh." >&2
    exit 1
  fi
done
installed_targets=$(rustup target list --installed)
for target in aarch64-apple-darwin x86_64-apple-darwin; do
  if ! grep -Fxq "$target" <<<"$installed_targets"; then
    echo "Install the Rust target first: rustup target add $target" >&2
    exit 1
  fi
done

mkdir -p "$ASSETS"
rm -f "$ASSETS/latest.json"
for arch in aarch64 x86_64; do
  case "$arch" in
    aarch64) dmg_arch=aarch64; zip_arch=arm64; archive=Esploro.app.tar.gz ;;
    x86_64) dmg_arch=x64; zip_arch=x64; archive=Esploro-x86_64.app.tar.gz ;;
  esac
  echo "Building release assets for $arch"
  NOTARIZE=1 TARGET="$arch-apple-darwin" SIGN_IDENTITY="$APPLE_SIGNING_IDENTITY" bash build/mac-app.sh

  dmg="$ASSETS/Esploro_${VERSION}_${dmg_arch}.dmg"
  hdiutil create -volname Esploro -srcfolder dist/Esploro.app -ov -format UDZO "$dmg" >/dev/null
  codesign --force --timestamp --sign "$APPLE_SIGNING_IDENTITY" "$dmg"
  codesign --verify --verbose=2 "$dmg"
  xcrun notarytool submit "$dmg" --key "$APPLE_API_KEY_PATH" --key-id "$APPLE_API_KEY" --issuer "$APPLE_API_ISSUER" --wait
  xcrun stapler staple "$dmg"
  spctl --assess --type open --context context:primary-signature "$dmg"

  zip="$ASSETS/Esploro-$zip_arch.zip"
  tarball="$ASSETS/$archive"
  rm -f "$zip" "$tarball.sig"
  ditto -c -k --keepParent --noextattr --norsrc dist/Esploro.app "$zip"
  COPYFILE_DISABLE=1 tar --no-xattrs -czf "$tarball" -C dist Esploro.app
  TAURI_SIGNING_PRIVATE_KEY_PASSWORD="${TAURI_SIGNING_PRIVATE_KEY_PASSWORD:-}" \
    npx --yes @tauri-apps/cli@2.10.1 signer sign "$tarball" -f "$TAURI_KEY_PATH" >/dev/null
  test -s "$tarball.sig"
done

node --input-type=module - "$ASSETS" "$VERSION" <<'JS'
import { readFileSync, writeFileSync, unlinkSync } from "node:fs";
import { join } from "node:path";

const [, , dir, version] = process.argv;
const repo = process.env.GH_REPO || "matija/esploro";
const tag = process.env.RELEASE_TAG || version;
const platforms = {};
for (const [platform, archive] of Object.entries({
  "darwin-aarch64": "Esploro.app.tar.gz",
  "darwin-x86_64": "Esploro-x86_64.app.tar.gz",
})) {
  const file = join(dir, `${archive}.sig`);
  platforms[platform] = {
    signature: readFileSync(file, "utf8").trim(),
    url: `https://github.com/${repo}/releases/download/${tag}/${archive}`,
  };
  unlinkSync(file);
}
const manifest = { version, notes: "", pub_date: new Date().toISOString(), platforms };
writeFileSync(join(dir, "latest.json"), JSON.stringify(manifest, null, 2) + "\n");
JS
