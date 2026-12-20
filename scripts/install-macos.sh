#!/usr/bin/env bash
# Build Gridfinity Planner and install it as a Mac app.
#
#   scripts/install-macos.sh               # installs to /Applications
#   scripts/install-macos.sh ~/Applications # or another folder
set -euo pipefail

if [[ "$(uname)" != "Darwin" ]]; then
  echo "This script makes a macOS app; run it on a Mac." >&2
  exit 1
fi

cd "$(dirname "$0")/.."

name="Gridfinity Planner"
exe="gridfinity-app"
dest="${1:-/Applications}"
version="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)"

cargo build --release -p gridfinity-app

app="target/release/$name.app"
rm -rf "$app"
mkdir -p "$app/Contents/MacOS"
cp "target/release/$exe" "$app/Contents/MacOS/$exe"

cat > "$app/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>$name</string>
  <key>CFBundleDisplayName</key><string>$name</string>
  <key>CFBundleIdentifier</key><string>io.github.vrih.gridfinity-planner</string>
  <key>CFBundleExecutable</key><string>$exe</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$version</string>
  <key>CFBundleVersion</key><string>$version</string>
  <key>LSMinimumSystemVersion</key><string>11.0</string>
  <key>LSApplicationCategoryType</key><string>public.app-category.utilities</string>
  <key>NSHighResolutionCapable</key><true/>
</dict>
</plist>
EOF

# Sign the bundle for this Mac only (ad hoc), so macOS accepts it as one app.
codesign --force --sign - "$app"

mkdir -p "$dest"
rm -rf "${dest:?}/$name.app"
cp -R "$app" "$dest/"
echo "Installed $dest/$name.app"
