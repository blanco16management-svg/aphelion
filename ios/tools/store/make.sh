#!/bin/zsh
# Draws the App Store pictures in both sizes. The app's screens are in tools/store/screens: real pictures from an iPhone 18 Pro.
cd "${0:A:h}/../.." && t=$(mktemp -d) && swiftc -O tools/store/main.swift -o $t/store && $t/store all store 1320 2868 && $t/store all store/6.3-inch 1206 2622; rm -rf $t
