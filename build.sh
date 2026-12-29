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
# The updater only takes an app that says the same number as Cargo.toml.
plutil -replace CFBundleShortVersionString -string "$(sed -nE 's/^version = "(.+)"$/\1/p' Cargo.toml | head -1)" "$app/Contents/Info.plist"
stamp=--timestamp
if [[ "${1:-}" == test ]]; then stamp=--timestamp=none; plutil -insert NSAppTransportSecurity.NSAllowsLocalNetworking -bool true "$app/Contents/Info.plist"; fi
sign() { codesign --force $stamp --options runtime --sign "Developer ID Application" "$@"; }

# The widgets for the desktop: a program of its own inside the app, and a folder that only the two of them can open.
team=$(security find-identity -v -p codesigning | sed -nE 's/.*Developer ID Application: .*\(([A-Z0-9]+)\)"$/\1/p' | head -1); group=$team.$id
plutil -replace AphelionGroup -string $group "$app/Contents/Info.plist"
w=$app/Contents/PlugIns/AphelionWidgets.appex; work=build/widgets; mkdir -p $work "$w/Contents/MacOS" "$w/Contents/Resources" "$app/Contents/Frameworks"
chips=($(uname -m)); [[ "${1:-}" == pack ]] && chips=(arm64 x86_64)
made=$work/${id}-${(j:-:)chips}
if [[ ! -f $made.appex || app/widgets/Widgets.swift -nt $made.appex || app/widgets/Reload.swift -nt $made.appex || build.sh -nt $made.appex ]]; then
  for c in $chips; do
    (xcrun swiftc -O -parse-as-library -application-extension -module-name AphelionWidgets -file-prefix-map "$PWD=/build" -target $c-apple-macos14.0 app/widgets/Widgets.swift -Xlinker -e -Xlinker _NSExtensionMain -o $work/w-$c) & one=$!
    (xcrun swiftc -O -parse-as-library -emit-library -module-name AphelionReload -file-prefix-map "$PWD=/build" -target $c-apple-macos14.0 app/widgets/Reload.swift -Xlinker -install_name -Xlinker @rpath/libAphelionReload.dylib -o $work/r-$c) & two=$!
    wait $one; wait $two
  done
  lipo -create $work/r-${^chips} -output $made.dylib; lipo -create $work/w-${^chips} -output $made.appex
fi
cp $made.appex "$w/Contents/MacOS/AphelionWidgets"; cp $made.dylib "$app/Contents/Frameworks/libAphelionReload.dylib"
cp app/widgets/icons/*.svg app/widgets/galaxy.webp "$w/Contents/Resources/"; cp fonts/InterVariable.ttf "$w/Contents/Resources/Aphelion.ttf"; cp app/widgets/Info.plist "$w/Contents/Info.plist"
for k in CFBundleShortVersionString CFBundleVersion; do plutil -replace $k -string "$(plutil -extract $k raw "$app/Contents/Info.plist")" "$w/Contents/Info.plist"; done
plutil -replace CFBundleIdentifier -string $id.widgets "$w/Contents/Info.plist"; plutil -replace AphelionGroup -string $group "$w/Contents/Info.plist"
[[ "${1:-}" == test ]] && plutil -replace NSAppTransportSecurity -json '{"NSAllowsLocalNetworking":true}' "$w/Contents/Info.plist"
cp app/aphelion.entitlements $work/app.entitlements
print '<?xml version="1.0" encoding="UTF-8"?><plist version="1.0"><dict><key>com.apple.security.app-sandbox</key><true/><key>com.apple.security.network.client</key><true/></dict></plist>' > $work/widgets.entitlements
for e in app widgets; do plutil -replace 'com\.apple\.security\.application-groups' -json "[\"$group\"]" $work/$e.entitlements; done

# Passkeys: macOS only lets browsers use them that Apple approved, and the proof is a profile inside the app. Save it as app/Aphelion.provisionprofile.
# An app that claims this right without the proof doesn't start at all, so nothing is claimed unless the profile is for this app and has the right in it.
profile=app/Aphelion.provisionprofile
if [[ $id == $real && -f $profile ]]; then
  security cms -D -i $profile -o $work/profile.plist
  inside() { plutil -extract "Entitlements.$1" raw -o - $work/profile.plist 2>/dev/null || true; }
  if [[ "$(inside 'com\.apple\.application-identifier')" == $team.$id && "$(inside 'com\.apple\.developer\.web-browser\.public-key-credential')" == true ]]; then
    cp $profile "$app/Contents/embedded.provisionprofile"
    plutil -insert AphelionPasskeys -bool true "$app/Contents/Info.plist"
    plutil -insert 'com\.apple\.developer\.web-browser\.public-key-credential' -bool true $work/app.entitlements
    plutil -insert 'com\.apple\.application-identifier' -string $team.$id $work/app.entitlements
    plutil -insert 'com\.apple\.developer\.team-identifier' -string $team $work/app.entitlements
    echo "With passkeys."
  else echo "WITHOUT passkeys: $profile is not for $team.$id, or Apple's approval is not in it." >&2; fi
else rm -f "$app/Contents/embedded.provisionprofile"; fi

# From the inside out.
sign "$app/Contents/Frameworks/libAphelionReload.dylib"; sign --entitlements $work/widgets.entitlements "$w"; sign --entitlements $work/app.entitlements "$app"
codesign --verify --deep --strict "$app"; echo "$app"
