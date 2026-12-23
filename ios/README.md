# Aphelion for iPhone

SwiftUI and Apple's WebKit. iPhone only, iOS 26 or later. Open `Aphelion.xcodeproj`, choose an iPhone simulator and press Run.

- `App/`: the app. `Widgets/`: the widgets and Control Center buttons. `Tests/`: the logic. `UITests/`: uses the app with real taps, against a small site inside the test.
- `App/Resources/ads.json`, `trackers.json`, `hosts.txt`: made from EasyList and EasyPrivacy by `tools/lists`. They come with the app and don't update by themselves yet, so make them again before each release.
- `App/Look/IconData.swift`: made from the desktop icons by `tools/icons.rs`.
- `App/Resources/stars.bin`: the galaxy's stars, made by `tools/galaxy`. The widgets' pictures of it are made by `tools/widgets/make.sh`.
- `store/`: the texts, answers and pictures for the App Store. The pictures are drawn by `tools/store/make.sh`.

## Before the App Store
1. Choose the team in Xcode, make an App Store Connect entry for `se.aphelion.browser`, then Product, Archive and Distribute. The widgets have an identifier of their own, `se.aphelion.browser.widgets`. Xcode registers it by itself when signing is automatic.
2. Run it on a real iPhone: Face ID, vibration, 120 Hz, memory and battery, the line around the Dynamic Island, and the buttons in Control Center. The simulator can't show those.
3. The privacy policy (`PRIVACY.md`) has to be on the web, because the app and the store link to it.
4. License: Aphelion is GPL-3.0, which is widely seen as clashing with Apple's terms. The owner of the code can add an exception for app stores (GPL section 7). Everyone else who adds code must agree to it too. uBlock's lists are left out of the iPhone app for this reason. EasyList and EasyPrivacy are used under CC BY-SA 3.0, with credit in Settings, Licenses.

## After that
- Default browser: ask Apple with their form. Then add `http` and `https` to Info.plist and a row in Settings.
- Block lists that update by themselves.
