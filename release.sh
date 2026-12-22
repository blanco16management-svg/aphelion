#!/bin/zsh
# release.sh → dist/Hush.dmg: for both kinds of Mac, signed and, when the login for it is saved, notarized by Apple.
#
# Save that login once, in your own Terminal (it asks for an app-specific password from account.apple.com):
#   xcrun notarytool store-credentials hush-notary --apple-id YOU@EXAMPLE.COM --team-id TEAMID
set -euo pipefail
cd "${0:A:h}"
# Without this the app carries your user name, in the paths of its error messages.
export RUSTFLAGS="--remap-path-prefix=$HOME=/build" CFLAGS="-ffile-prefix-map=$HOME=/build"
for t in aarch64 x86_64; do cargo build --release --target $t-apple-darwin; done
./build.sh pack
app=build/Hush.app; mkdir -p dist; work=$(mktemp -d)
profile=""; for p in ${NOTARY_PROFILE:-} hush-notary dropwave-notary; do if xcrun notarytool history --keychain-profile $p >/dev/null 2>&1; then profile=$p; break; fi; done
notarize() { [[ -n "$profile" ]] || return 0; xcrun notarytool submit "$1" --keychain-profile $profile --wait; xcrun stapler staple "$2"; }
ditto -c -k --keepParent $app $work/app.zip; notarize $work/app.zip $app

venv=$HOME/.local/dmgbuild
if [[ ! -x $venv/bin/dmgbuild ]]; then python3 -m venv $venv; $venv/bin/pip install --quiet dmgbuild==1.6.7; fi
rm -f dist/Hush.dmg
$venv/bin/dmgbuild -s app/dmg/layout.py -D app=$PWD/$app -D dir=$PWD/app/dmg -D icon=$PWD/build/Hush.icns Hush dist/Hush.dmg 2> >(grep -v deprecated >&2) >/dev/null
codesign --force --timestamp --sign "Developer ID Application" dist/Hush.dmg
notarize dist/Hush.dmg dist/Hush.dmg
[[ -n "$profile" ]] && echo "Notarized." || echo "Signed, but NOT notarized: no saved login."
ls -lh dist
