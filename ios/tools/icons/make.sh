#!/bin/zsh
# Draws the app icons you can choose between, and the small pictures of them inside the app.
# tools/icons/make.sh           into the app
# tools/icons/make.sh <folder>  only to look at, or - for into the app, with names after it to draw just those
set -e
ios=${0:A:h:h:h}; t=$(mktemp -d)
swiftc -O $ios/tools/icons/main.swift $ios/tools/icons/paint.swift $ios/tools/widgets/still.swift $ios/App/Look/Mark.swift $ios/App/Dots/Galaxy.swift $ios/App/Dots/Tone.swift $ios/App/Look/Icon.swift $ios/App/Look/IconData.swift -o $t/make
$t/make $ios "$@"
rm -r $t
