# Aphelion for iPhone

SwiftUI and Apple's WebKit. iPhone only, iOS 26 or later.

Tor is written in Rust and has to be built once first: `rustup target add aarch64-apple-ios aarch64-apple-ios-sim`, then `ios/tools/tor/make.sh`. After that, open `Aphelion.xcodeproj`, choose an iPhone simulator and press Run.

- `App/`: the app. `Widgets/`: the widgets and Control Center buttons. `Tests/`: the logic. `UITests/`: uses the app with real taps, against a small site inside the test.
- `App/Handle/`: @handles, all of it. `Share/`: "Open in Aphelion" in the share menu.
- `App/Resources/libraries.txt`: the licenses of everything inside Tor, made by `tools/licenses.py`. Run it again when `tor/Cargo.lock` changes.
- `tor/`: Tor for private tabs, with the same client as on Mac and Windows. It shares `src/socks.rs` with them.
- `App/Resources/ads.json`, `trackers.json`, `hide.json`, `hosts.txt`: made from EasyList and EasyPrivacy by `tools/lists`. They come with the app, and newer ones come from aphelionbrowser.com/lists: `tools/lists/pack.py` packs them, and `.github/workflows/lists.yml` does all of it once a week. `rules-version.txt` is the day they are from. Phones take whichever is newer.
- `App/Look/IconData.swift`: made from the desktop icons by `tools/icons.rs`.
- `App/Resources/stars.bin`: the galaxy's stars, made by `tools/galaxy`. The widgets' pictures of it are made by `tools/widgets/make.sh`.
- `store/`: the texts, answers and pictures for the App Store. The pictures are drawn by `tools/store/make.sh`.

## Before the App Store
1. Choose the team in Xcode, make an App Store Connect entry for `se.aphelion.browser`, then Product, Archive and Distribute. The widgets have an identifier of their own, `se.aphelion.browser.widgets`. Xcode registers it by itself when signing is automatic.
2. Run it on a real iPhone: Face ID, vibration, 120 Hz, memory and battery, the light around the Dynamic Island and how pulling a page down feels, and the buttons in Control Center. The simulator can't show those.
3. The privacy policy (`PRIVACY.md`) has to be on the web, because the app and the store link to it.
4. License: Aphelion is GPL-3.0, which is widely seen as clashing with Apple's terms. The owner of the code can add an exception for app stores (GPL section 7). Everyone else who adds code must agree to it too. uBlock's lists are left out of the iPhone app for this reason. EasyList and EasyPrivacy are used under CC BY-SA 3.0, with credit in Settings, Licenses.

## After that
- Syncing favorites, open tabs and "Send a page" between iPhone, Mac and Windows, encrypted from end to end.
- Default browser, once Apple allows it: `store/default-browser.md`.

## Two switches
In the project's build settings. `APHELION_HANDLES = NO` builds the app without @handles: none of their code is in it. `APHELION_DEFAULT_BROWSER = YES` adds Apple's permission for the default browser. Only use it once Apple has given it.
