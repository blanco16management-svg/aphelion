#!/bin/zsh
# publish.sh → the version in Cargo.toml goes out, for Mac and Windows at once.
# 2.3.0 goes to everyone (Stable). 2.3.0-beta.1 only goes to people who chose Beta in Settings, and the website's download stays what it was.
# It builds and signs the Mac's file on this computer, takes the Windows files GitHub built and tried from the same source, and puts
# them on one release, together with the code, the list for the updater and the text from dist-notes. Nothing is public before the very last step, and any problem stops it.
set -euo pipefail
cd "${0:A:h}"
stop() { print -u2 "Nothing was published. $1"; exit 1; }
v=$(sed -nE 's/^version = "(.+)"$/\1/p' Cargo.toml | head -1); at=$(git rev-parse HEAD); notes=dist-notes/$v.md
[[ $v =~ '^[0-9]+\.[0-9]+\.[0-9]+(-beta\.[1-9][0-9]*)?$' ]] || stop "$v is not a version people can get: 2.3.0 or 2.3.0-beta.1."
beta=""; [[ $v == *-beta.* ]] && beta=1; list=newest.json; [[ -n $beta ]] && list=beta.json
[[ -z "$(git status --porcelain)" ]] || stop "There are changes here that are not saved in git."
[[ -f $notes ]] || stop "$notes is missing."
gh auth status >/dev/null 2>&1 || stop "Log in to GitHub first: gh auth login"
if gh release view v$v >/dev/null 2>&1; then stop "$v is out already."; fi
# Notes and tests may be newer than that build, everything else is exactly the same.
run=""
gh run list -w release.yml -s success -L 20 --json databaseId,headSha -q '.[]|"\(.databaseId) \(.headSha)"' | while read -r id sha; do
  if [[ -z "$run" ]] && git diff --quiet $sha $at -- . ':!dist-notes' ':!test' ':!publish.sh' 2>/dev/null; then run=$id; fi
done
[[ -n "$run" ]] || stop "GitHub has no finished Windows build of this version. Start one: gh workflow run release.yml --ref $(git branch --show-current)"
./release.sh
# A Mac refuses a download Apple hasn't checked.
xcrun stapler validate dist/Aphelion.dmg >/dev/null || stop "Apple hasn't checked Aphelion.dmg: the login for that is missing, see release.sh."
rm -f dist/Aphelion-Setup.exe dist/Aphelion-Windows.zip
gh run download $run -n windows-download -D dist
# The code this version is made from, because the license promises it.
# SOURCE=folder takes a folder instead, for a copy that also has the iPhone app in it (ios/store/move/export.sh makes one).
rm -f dist/Aphelion-Source.zip
if [[ -n ${SOURCE:-} ]]; then
  for f in Cargo.toml Cargo.lock; do cmp -s $SOURCE/$f $f || stop "The code in $SOURCE is not this version."; done
  t=$(mktemp -d); cp -R $SOURCE $t/Aphelion-$v; (cd $t && zip -qry $OLDPWD/dist/Aphelion-Source.zip Aphelion-$v); rm -rf $t
else git archive --format=zip --prefix=Aphelion-$v/ -o dist/Aphelion-Source.zip $at; fi
# What Aphelion asks aphelionbrowser.com for: the newest number, its two files and their checksums.
rm -f dist/newest.json dist/beta.json
# Each is signed with the key in this Mac's keychain, and looked at the way the app will: without a good signature nobody gets the version.
signs=(); for f in Aphelion.dmg Aphelion-Setup.exe; do
  sum=$(shasum -a 256 dist/$f | cut -d' ' -f1); sign=$(node sign.mjs sign $v $f $sum) || stop "The update key is missing or locked, see sign.mjs."
  node sign.mjs check $v $f $sum $sign || stop "The app wouldn't take the signature on $f."; signs+=($f $sum $sign)
done
python3 - $v $signs > dist/$list <<'E'
import json, sys
v, *a = sys.argv[1:]
print(json.dumps({"tag_name": "v" + v, "assets": [{"name": f, "browser_download_url": f"https://aphelionbrowser.com/update/v{v}/{f}", "digest": "sha256:" + sha, "signature": sign} for f, sha, sign in zip(a[::3], a[1::3], a[2::3])]}, indent=1))
E
files=(dist/Aphelion.dmg dist/Aphelion-Setup.exe dist/Aphelion-Windows.zip dist/Aphelion-Source.zip dist/$list)
for f in $files; do [[ -s $f ]] || stop "$f is missing."; done
if [[ -n $beta ]]; then
  # Never the newest release for GitHub, so the website goes on handing out the stable one.
  gh release create v$v $files --target $at --title "Aphelion ${v/-beta./ beta }" --notes-file $notes --prerelease
  gh release view beta >/dev/null 2>&1 || gh release create beta --target $at --prerelease --title "The newest beta" --notes "The list that Aphelion reads when Beta is chosen in Settings. The files are on the beta itself."
  # Last, because from here on people get it.
  gh release upload beta dist/beta.json --clobber
else gh release create v$v $files --target $at --title "Aphelion ${v%.0}" --notes-file $notes --latest; fi
