#!/usr/bin/env bash
set -euo pipefail

: "${APPLE_CERTIFICATE_BASE64:?}" "${APPLE_CERTIFICATE_PASSWORD:?}" "${APPLE_API_KEY_P8:?}"
: "${APPLE_SIGNING_IDENTITY:?}" "${APPLE_API_KEY:?}" "${APPLE_API_ISSUER:?}" "${TAURI_SIGNING_PRIVATE_KEY:?}"

signing=$(mktemp -d "${RUNNER_TEMP:?}/esploro-signing.XXXXXXXX")
keychain="$signing/release.keychain-db"
cleanup() {
  security delete-keychain "$keychain" >/dev/null 2>&1 || true
  rm -rf "$signing"
}
trap cleanup EXIT

export APPLE_API_KEY_PATH="$signing/AuthKey.p8"
export TAURI_SIGNING_PRIVATE_KEY_PATH="$signing/esploro.key"
(
  umask 077
  printf '%s\n' "$APPLE_API_KEY_P8" > "$APPLE_API_KEY_PATH"
  printf '%s' "$TAURI_SIGNING_PRIVATE_KEY" | tr -d '[:space:]' > "$TAURI_SIGNING_PRIVATE_KEY_PATH"
  printf '%s' "$APPLE_CERTIFICATE_BASE64" | base64 -D > "$signing/certificate.p12"
)

password=$(openssl rand -hex 32)
security create-keychain -p "$password" "$keychain"
security set-keychain-settings -lut 7200 "$keychain"
security unlock-keychain -p "$password" "$keychain"
security import "$signing/certificate.p12" -k "$keychain" -f pkcs12 -P "$APPLE_CERTIFICATE_PASSWORD" -T /usr/bin/codesign >/dev/null
security set-key-partition-list -S apple-tool:,apple: -k "$password" "$keychain" >/dev/null
security list-keychains -d user -s "$keychain"
rm -f "$signing/certificate.p12"
unset APPLE_CERTIFICATE_BASE64 APPLE_CERTIFICATE_PASSWORD APPLE_API_KEY_P8 TAURI_SIGNING_PRIVATE_KEY

bash build/release-assets.sh "$@"
