#!/bin/bash
# Builds dist/Esploro.app from the Rune crate. Ad-hoc signed unless SIGN_IDENTITY names a
# Developer ID certificate. Set NOTARIZE=1 with APPLE_API_KEY_PATH, APPLE_API_KEY and
# APPLE_API_ISSUER to notarize the zip produced beside the bundle.
set -euo pipefail
cd "$(dirname "$0")/.."

target=${TARGET:-$(rustc -vV | sed -n 's/^host: //p')}
cargo build --release --locked -p esploro-app --target "$target"
version=$(sed -n 's/^version = "\(.*\)"/\1/p' crates/esploro-app/Cargo.toml | head -1)

app=dist/Esploro.app
rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp "target/$target/release/esploro" "$app/Contents/MacOS/Esploro"
strip "$app/Contents/MacOS/Esploro" || true

if [ -f src-tauri/icons/icon.icns ]; then
  cp src-tauri/icons/icon.icns "$app/Contents/Resources/icon.icns"
fi

cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>Esploro</string>
  <key>CFBundleDisplayName</key><string>Esploro</string>
  <key>CFBundleIdentifier</key><string>app.esploro</string>
  <key>CFBundleExecutable</key><string>Esploro</string>
  <key>CFBundleIconFile</key><string>icon</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$version</string>
  <key>CFBundleVersion</key><string>$version</string>
  <key>LSMinimumSystemVersion</key><string>13.0</string>
  <key>NSHighResolutionCapable</key><true/>
  <key>NSPrincipalClass</key><string>NSApplication</string>
</dict>
</plist>
PLIST

if [ -n "${SIGN_IDENTITY:-}" ]; then
  codesign --force --options runtime --timestamp --sign "$SIGN_IDENTITY" "$app/Contents/MacOS/Esploro"
  codesign --force --options runtime --timestamp --sign "$SIGN_IDENTITY" "$app"
else
  codesign --force --sign - "$app/Contents/MacOS/Esploro"
  codesign --force --sign - "$app"
fi

if [ "${NOTARIZE:-0}" = "1" ]; then
  : "${APPLE_API_KEY_PATH:?}" "${APPLE_API_KEY:?}" "${APPLE_API_ISSUER:?}"
  zip="$app.zip"
  rm -f "$zip"
  ditto -c -k --keepParent "$app" "$zip"
  xcrun notarytool submit "$zip" --key "$APPLE_API_KEY_PATH" --key-id "$APPLE_API_KEY" --issuer "$APPLE_API_ISSUER" --wait
  xcrun stapler staple "$app"
  rm -f "$zip"
fi

echo "Built $app (version $version)"
