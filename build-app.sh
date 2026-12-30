#!/bin/zsh
# dist/Menulator.app paketini oluşturur.
set -e
cd "${0:A:h}"
cargo build --release --bin menulator
APP=dist/Menulator.app
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS"
cp target/release/menulator "$APP/Contents/MacOS/Menulator"
cat > "$APP/Contents/Info.plist" <<'P'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>CFBundleName</key><string>Menulator</string>
  <key>CFBundleDisplayName</key><string>Menulator</string>
  <key>CFBundleIdentifier</key><string>local.menulator</string>
  <key>CFBundleExecutable</key><string>Menulator</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>0.1.0</string>
  <key>CFBundleVersion</key><string>1</string>
  <key>LSMinimumSystemVersion</key><string>12.0</string>
  <key>LSUIElement</key><true/>
  <key>NSHighResolutionCapable</key><true/>
</dict></plist>
P
codesign --force --sign - "$APP"
echo "Hazır: $PWD/$APP"
