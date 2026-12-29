#!/bin/zsh
# Draws the App Store pictures in both sizes. The app's screens are in tools/store/screens: real pictures from an iPhone 17.
# STYLE=open draws the other direction, without phones.
cd "${0:A:h}/../.." && export STYLE=${STYLE:-phones} && t=$(mktemp -d) && swiftc -O tools/store/main.swift -o $t/store && $t/store all store 1320 2868 && $t/store all store/6.3-inch 1206 2622; rm -rf $t
