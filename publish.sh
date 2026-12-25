#!/bin/zsh
# publish.sh → the version in Cargo.toml goes out, for Mac and Windows at once.
# It builds and signs the Mac's file on this computer, takes the Windows files GitHub built and tried from the same source, and puts
# all three on one release with the text from dist-notes. Nothing is public before the very last step, and any problem stops it.
set -euo pipefail
cd "${0:A:h}"
stop() { print -u2 "Nothing was published. $1"; exit 1; }
v=$(sed -nE 's/^version = "(.+)"$/\1/p' Cargo.toml | head -1); at=$(git rev-parse HEAD); notes=dist-notes/$v.md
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
files=(dist/Aphelion.dmg dist/Aphelion-Setup.exe dist/Aphelion-Windows.zip)
for f in $files; do [[ -s $f ]] || stop "$f is missing."; done
gh release create v$v $files --target $at --title "Aphelion ${v%.0}" --notes-file $notes
