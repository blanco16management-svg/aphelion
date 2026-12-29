#!/bin/zsh
# Makes the widgets' pictures and symbols again, after the galaxy or an icon has changed.
set -e
ios=${0:A:h:h:h}; t=$(mktemp -d)
swiftc -O $ios/tools/widgets/main.swift $ios/tools/widgets/still.swift $ios/App/Look/Mark.swift $ios/App/Dots/Galaxy.swift $ios/App/Dots/Tone.swift $ios/App/Dots/Seats.swift $ios/App/Look/Icon.swift $ios/App/Look/IconData.swift -o $t/make
$t/make $ios
rm -r $t
