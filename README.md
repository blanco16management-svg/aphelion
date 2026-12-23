<div align="center">

<img src=".github/media/banner.webp" width="100%" alt="Aphelion. A fast browser for Mac and Windows that blocks ads and trackers.">

<br><br>

<p><a href="https://github.com/blanco16management-svg/aphelion/releases/latest"><picture><source media="(prefers-color-scheme: dark)" srcset=".github/media/get-mac-light.webp"><img src=".github/media/get-mac.webp" height="46" alt="Download for Mac"></picture></a>&nbsp;&nbsp;<a href="https://github.com/blanco16management-svg/aphelion/releases/latest"><picture><source media="(prefers-color-scheme: dark)" srcset=".github/media/get-windows-light.webp"><img src=".github/media/get-windows.webp" height="46" alt="Download for Windows"></picture></a></p>

<sub>macOS 14 or later · Windows 10 or 11 · free, and stays that way</sub>

<sub>Aphelion was called Hush. Version 1.0, shown here, isn't out yet: until then, the download is Hush 0.2.</sub>

<br><br>

### A home screen with nothing to sell

No news and no ads. Only the time, your favorites, a search field,<br>and a galaxy you can turn with the mouse. It moves with your music.

<br>

<img src=".github/media/home.webp" width="100%" alt="The home screen: a colored galaxy, a clock, a search field and favorites">

<br><br>

### Ads and trackers are blocked

From the first page you open. The shield shows which companies a page talks to and what was stopped.<br>When a site doesn't work, one click on <b>Fix this page</b> makes Aphelion step back there.

<br>

<img src=".github/media/shield.webp" width="100%" alt="The shield panel over a NASA page: six requests stopped">

<br><br>

### Your bank and your work, kept apart

Profiles have their own logins, in the same window. Tell Aphelion which sites belong where, and they open there by themselves.<br>Each profile has its own connection: the normal one, encrypted lookups, or Tor.

<br>

<img src=".github/media/profiles.webp" width="100%" alt="Settings with three profiles: Everyday, Bank and Work">

<br><br>

### Private windows, with Tor

History and logins are not saved, and everything is deleted when you close the window. Lock it with Touch ID or Windows Hello.<br>Tor is built in. If it can't connect, pages wait. They never use your own connection instead.

<br>

<img src=".github/media/private.webp" width="100%" alt="A private window that is connected to Tor">

<br><br>

### Only the article

Reader takes away everything else. Choose your size, on white, sepia or black.

<br>

<img src=".github/media/reader.webp" width="100%" alt="An article about Voyager 1 in the reader">

<br><br>

### Music in the bar

Cover, song, pause and skip, for any tab that makes a sound.<br>One tab too loud? Click its speaker.

<br>

<img src=".github/media/music.webp" width="100%" alt="The music player over a web page">

<br><br>

### Its own developer tools

Elements, console, network, sources, storage and a page report, made for Aphelion.<br>Pick an element, edit its styles, try the page as a phone.

<br>

<img src=".github/media/developer.webp" width="100%" alt="Developer tools under a web page">

</div>

<br><br>

## And also

- **Well-known block lists**, from EasyList and uBlock, are built in and renewed once a day.
- **Tabs sort themselves** into groups. The sorting happens on your computer and learns when you correct it.
- **Many tabs stay readable.** They scroll instead of shrinking, the ones you always use can be pinned, and a list finds any of them by name.
- **Links without the tracking codes**. Aphelion also asks before a site reaches your router or printer, and sends the Global Privacy Control signal, which asks sites not to sell or share your data. Some have to follow it, others may ignore it.
- **Videos pop out** into a small window that stays on top while you do something else.
- **Split view** for two pages side by side.
- **Old tabs sleep**, so forty of them don't slow you down.
- **Logins** go in your Mac's keychain or Windows' Credential Manager, not in a file.
- **Downloads you can follow**, stop and continue, right from the bar.
- **Notifications, bookmarks, history**, all where you expect them.
- **A short introduction** the first time, which can bring your bookmarks and history along from Chrome, Edge or Brave.

## What Aphelion knows about you

Nothing. There is no account, no statistics and no server. These are the only things Aphelion fetches by itself:

- new block lists, once a day, from the people who make them
- a new version of Aphelion, once a day, from GitHub. It is checked before it goes in, and you can turn it off
- icons and covers for sites you visit or save as favorites
- the Tor network, when you ask for it
- the addresses of sites from Quad9, Mullvad or Cloudflare, only for profiles with encrypted lookups

The web engine also checks sites against a list of dangerous ones. It is off when you use Tor, and on Windows in every private window. The full text is in the [privacy policy](PRIVACY.md).

## If you have Hush

Aphelion is Hush with a new name. Download it once by hand, because Hush can't update itself to the new name. The first time you open Aphelion, your tabs, bookmarks, history, settings and logins come along.

- **Mac:** quit Hush, put Aphelion in Applications, open it, then delete the old Hush app.
- **Windows:** run the installer. It replaces Hush.

## Good to know

- Aphelion uses the engine your system already has: WebKit on Mac, WebView2 on Windows. That keeps it small and gets you security updates with the system.
- Apple hasn't looked through the Mac download yet, so your Mac stops it the first time. Open **System Settings**, then **Privacy & Security**, and choose **Open Anyway**.
- The Windows download isn't signed yet, so Windows says it doesn't know the maker. Choose **More info**, then **Run anyway**.
- There are no extensions. That is on purpose.
- An iPhone version is coming, and so is the Microsoft Store. The iPhone code is in [ios](ios).
- Google turns most Tor visitors away, so those windows search with DuckDuckGo.

## Build it

You need [Rust](https://rustup.rs).

```sh
./build.sh                # Mac: build/Aphelion.app (signing needs your own Developer ID)
cargo build --release     # Windows: target/release/aphelion.exe
```

<details>
<summary>How it's put together</summary>

<br>

| | |
| --- | --- |
| `src/*.rs` | What both systems share: windows, tabs, groups, storage, Tor, the drawing of the bar |
| `src/mac` | The Mac's window, pages and menus (AppKit, WebKit) |
| `src/pc` | The same for Windows (Win32, Direct2D, WebView2) |
| `src/pages` | Home screen, settings, developer tools and the scripts Aphelion adds to pages |
| `lists` | Block lists, compiled into the app |
| `test` | Scripts that drive the real app and photograph it |

There is no framework and no second browser inside.

</details>

## License

[GPL-3.0](LICENSE). The block lists belong to [their makers](lists/README.md). The font is [Inter](https://rsms.me/inter/), under the [SIL Open Font License](fonts/OFL.txt). Aphelion also stands on [Arti](https://gitlab.torproject.org/tpo/core/arti), [adblock-rust](https://github.com/brave/adblock-rust) and [SQLite](https://sqlite.org).
