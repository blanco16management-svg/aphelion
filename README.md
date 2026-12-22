<div align="center">

<img src=".github/media/icon.png" width="104" alt="">

# Hush

**The internet, turned down a little.**

A fast browser for Mac and Windows with the ads, trackers and noise taken out.

[![Download for Mac](https://img.shields.io/badge/Download_for_Mac-0a84ff?style=for-the-badge&logo=apple&logoColor=white)](https://github.com/blanco16management-svg/hush/releases/latest/download/Hush.dmg)
&nbsp;
[![Download for Windows](https://img.shields.io/badge/Download_for_Windows-0a84ff?style=for-the-badge)](https://github.com/blanco16management-svg/hush/releases/latest/download/Hush-Setup.exe)

<sub>macOS 14 or later · Windows 10 or 11 · free, and stays that way</sub>

<br>

<img src=".github/media/home.png" width="900" alt="The Hush home screen: a large clock standing on dark water, with search, favorites and the song that is playing">

</div>

## Quiet, not empty

<table>
<tr>
<td width="50%"><img src=".github/media/music.png" alt="The music panel over a web page"></td>
<td>

### Whatever is playing, one click away

A small note in the bar opens the player: cover, song, pause, skip. It works with any tab that makes a sound.

One tab too loud? Click its speaker, or press <kbd>⇧</kbd> <kbd>⌘</kbd> <kbd>M</kbd>.

</td>
</tr>
<tr>
<td>

### Private windows that mean it

Nothing is saved, and it all goes when the window does. Press <kbd>Esc</kbd> three times and it's gone right now. Lock it with Touch ID or Windows Hello.

*Hide where I am* sends that window through the Tor network, which is built in. If Tor can't connect, pages wait. They never quietly fall back to your own connection.

</td>
<td width="50%"><img src=".github/media/private.png" alt="A private window that says: This never happened."></td>
</tr>
<tr>
<td width="50%"><img src=".github/media/dev.png" alt="Developer tools under a web page"></td>
<td>

### Its own developer tools

Elements, console, network, sources, storage and a page report, made for Hush. Pick an element, edit its styles, try the page as a phone. The engine's own debugger is one more click away.

</td>
</tr>
</table>

## Also in there

- **Ads and trackers are blocked** from the first second, with the EasyList and uBlock lists.
- **Tabs sort themselves** into groups. The sorting happens on your computer and learns when you correct it.
- **Split view** for two pages side by side.
- **Old tabs sleep**, so forty of them don't slow you down.
- **A home screen with a pulse.** The lights on the water move with your music.
- **Logins** go in your Mac's keychain or Windows' Credential Manager, not in a file.
- **Notifications, downloads, bookmarks, history**, and an import from Brave.

## What Hush knows about you

Nothing, because there is nobody to tell. No account, no statistics, no server. These are the only things Hush fetches by itself:

- new block lists, once a day, from the people who make them
- icons and covers for sites you visit or save as favorites
- the Tor network, when you ask for it

On Windows, Microsoft's engine also checks sites against its list of dangerous ones. That is off in private windows.

## Good to know

- Hush uses the engine your system already has: WebKit on Mac, WebView2 on Windows. That keeps it small and gets you security updates with the system.
- Apple hasn't looked through the Mac download yet, so your Mac stops it the first time. Open **System Settings**, then **Privacy & Security**, and choose **Open Anyway**.
- The Windows download isn't signed yet, so Windows says it doesn't know the maker. Choose **More info**, then **Run anyway**.
- There are no extensions. That is on purpose.
- Google turns most Tor visitors away, so those windows search with DuckDuckGo.

## Build it

You need [Rust](https://rustup.rs).

```sh
./build.sh                # Mac: build/Hush.app (signing needs your own Developer ID)
cargo build --release     # Windows: target/release/hush.exe
```

<details>
<summary>How it's put together</summary>

<br>

| | |
| --- | --- |
| `src/*.rs` | What both systems share: windows, tabs, groups, storage, Tor, the drawing of the bar |
| `src/mac` | The Mac's window, pages and menus (AppKit, WebKit) |
| `src/pc` | The same for Windows (Win32, Direct2D, WebView2) |
| `src/pages` | Home screen, settings, developer tools and the scripts Hush adds to pages |
| `lists` | Block lists, compiled into the app |
| `test` | Scripts that drive the real app and photograph it |

There is no framework and no second browser inside.

</details>

## License

[GPL-3.0](LICENSE). The block lists belong to [their makers](lists/README.md). Hush also stands on [Arti](https://gitlab.torproject.org/tpo/core/arti), [adblock-rust](https://github.com/brave/adblock-rust) and [SQLite](https://sqlite.org).
