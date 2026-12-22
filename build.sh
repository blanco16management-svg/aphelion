#!/bin/zsh
# build.sh        → build/Aphelion.app
# build.sh pack   → the same from both release builds, for Intel and Apple chips (used by release.sh)
# build.sh test   → build/AphelionTest.app: debug build with the test driver and its own website data
set -euo pipefail
cd "${0:A:h}"
# The real app keeps the bundle id it had as Hush: website data, saved logins and the default-browser choice hang on it.
real=se.hush.browser
if [[ "${1:-}" == test ]]; then cargo build --features drive; bin=target/debug/aphelion; app=build/AphelionTest.app; id=se.aphelion.test
elif [[ "${1:-}" == pack ]]; then mkdir -p build; lipo -create target/{aarch64,x86_64}-apple-darwin/release/aphelion -output build/aphelion-both; bin=build/aphelion-both; app=build/Aphelion.app; id=$real
else cargo build --release; bin=target/release/aphelion; app=build/Aphelion.app; id=$real; fi
mkdir -p build "$app/Contents/MacOS" "$app/Contents/Resources"
if [[ ! -f build/Aphelion.icns || design/icon.svg -nt build/Aphelion.icns || design/icon-small.svg -nt build/Aphelion.icns ]]; then
  set_dir=$(mktemp -d)/Aphelion.iconset; mkdir "$set_dir"
  swift app/icon.swift mac "$set_dir"; iconutil -c icns "$set_dir" -o build/Aphelion.icns
fi
cp "$bin" "$app/Contents/MacOS/aphelion"; cp app/Info.plist "$app/Contents/Info.plist"; cp build/Aphelion.icns "$app/Contents/Resources/"
plutil -replace CFBundleIdentifier -string $id "$app/Contents/Info.plist"
stamp=--timestamp
if [[ "${1:-}" == test ]]; then stamp=--timestamp=none; plutil -insert NSAppTransportSecurity.NSAllowsLocalNetworking -bool true "$app/Contents/Info.plist"; fi
codesign --force $stamp --options runtime --entitlements app/aphelion.entitlements --sign "Developer ID Application" "$app"
codesign --verify --strict "$app"; echo "$app"
