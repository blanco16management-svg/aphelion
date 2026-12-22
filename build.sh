#!/bin/zsh
# build.sh        → build/Hush.app
# build.sh pack   → the same from both release builds, for Intel and Apple chips (used by release.sh)
# build.sh test   → build/HushTest.app: debug build with the test driver and its own website data
set -euo pipefail
cd "${0:A:h}"
if [[ "${1:-}" == test ]]; then cargo build --features drive; bin=target/debug/hush; app=build/HushTest.app; id=se.hush.test
elif [[ "${1:-}" == pack ]]; then mkdir -p build; lipo -create target/{aarch64,x86_64}-apple-darwin/release/hush -output build/hush-both; bin=build/hush-both; app=build/Hush.app; id=se.hush.browser
else cargo build --release; bin=target/release/hush; app=build/Hush.app; id=se.hush.browser; fi
mkdir -p build "$app/Contents/MacOS" "$app/Contents/Resources"
if [[ ! -f build/Hush.icns ]]; then
  set_dir=$(mktemp -d)/Hush.iconset; mkdir "$set_dir"
  swift app/icon.swift design/icon-1.svg "$set_dir"; iconutil -c icns "$set_dir" -o build/Hush.icns
fi
cp "$bin" "$app/Contents/MacOS/hush"; cp app/Info.plist "$app/Contents/Info.plist"; cp build/Hush.icns "$app/Contents/Resources/"
plutil -replace CFBundleIdentifier -string $id "$app/Contents/Info.plist"
stamp=--timestamp
if [[ "${1:-}" == test ]]; then stamp=--timestamp=none; plutil -insert NSAppTransportSecurity.NSAllowsLocalNetworking -bool true "$app/Contents/Info.plist"; fi
codesign --force $stamp --options runtime --entitlements app/hush.entitlements --sign "Developer ID Application" "$app"
codesign --verify --strict "$app"; echo "$app"
