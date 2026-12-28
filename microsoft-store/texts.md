# Microsoft Store texts

Everything to paste into Partner Center. Easier: open `page.html`, where each text has a Copy button.
The number after each heading is Microsoft's limit. After a change here, run `node microsoft-store/pictures/make.mjs page`.

## Product name (256)
Aphelion Web Browser

## Short description (270)
A fast, calm browser that blocks ads and trackers from the first page. Private windows with Tor, profiles with their own logins, Chrome extensions, and a galaxy on your home screen. Free, no account needed.

## Description (10000)
Aphelion is a browser that blocks ads and trackers from the first page you open. It is free, you need no account, and what you do in it is not collected. It shows web pages with Microsoft Edge WebView2, which is part of Windows 11 and of most computers with Windows 10.

BLOCKS ADS AND TRACKERS
Well-known block lists are built in and turned on from the start. The shield in the address bar shows which companies a page talks to and how many requests were stopped.

FIX THIS PAGE
When a site doesn't work, one click makes Aphelion step back there and load it again. It asks if that helped, and you can undo it.

PROFILES IN ONE WINDOW
Keep your bank or your work apart from everything else, with logins of its own. Tell Aphelion which sites belong there, and they open there by themselves.

PRIVATE WINDOWS, WITH TOR IF YOU WANT
History and logins are not saved, and everything is deleted when you close the window. Turn on Tor to hide your location from the sites you visit. If Tor can't connect, pages wait. They never use your own connection instead. Private windows are hidden in screenshots, and lock when you are away.

A HOME SCREEN WITH NOTHING TO SELL
No news, no ads, no suggestions from sponsors. Only the time, your favorites, a search field, and a galaxy. Add widgets like the weather, and choose the background, the colors and where everything stands.

TABS THAT TIDY THEMSELVES
Tabs that belong together are grouped, with a name and a color you can change. Drag a tab out to give it its own window, or put two pages next to each other. Rest the mouse on a tab to see how much memory it uses.

EXTENSIONS
Add extensions from the Chrome Web Store. You see first what each one may do. Some are built in: dark pages, video speed, a calmer YouTube, read aloud, and focus.

READ WITHOUT THE CLUTTER
Reader shows only the article, in your size, on white, sepia or black. Videos can pop out into a small window that stays on top.

LOGINS STAY ON YOUR COMPUTER
Aphelion saves them in Windows' Credential Manager, not in a file and not on a server. You can lock private windows with Windows Hello.

MADE FOR DEVELOPERS TOO
Elements, console, network, sources, storage and a page report, in tools made for Aphelion.

A NAME OF YOUR OWN, IF YOU WANT ONE
Choose an @handle, like @nova. It takes no email and no password, and you get a page you can share. You never have to.

HELP FROM THE PERSON WHO MAKES IT
Write in the chat beside your tabs. It is end-to-end encrypted, and closing it deletes every message on both sides.

WHAT IS KEPT ABOUT YOU
Your history, tabs and bookmarks stay on your computer, and there are no statistics about what you do. A small server is used only for things you choose: an @handle, the weather, the chat, and a report after a crash. The privacy policy says exactly what it keeps.

## Product features (200 each)
Blocks ads and trackers from the first page
Shows which companies a page talks to
Fixes a page that doesn't work with one click
Profiles with their own logins, in the same window
Opens your bank or work sites in their own profile by itself
Private windows that delete everything when you close them
Tor built into private windows and profiles
Encrypted lookups, so your network can't see which addresses you ask for
Removes tracking codes from links
Asks before a site reaches devices on your home network
Two pages next to each other
Reader for articles, with your text size
Videos in a small window that stays on top
Logins saved in Windows' Credential Manager
Imports bookmarks and history from the browser you used before
Extensions from the Chrome Web Store
Tab groups with names and colors, and tabs you can drag into a window of their own
Developer tools for elements, console, network and storage
No account needed, and no statistics about what you do

## Search terms (7)
browser
ad blocker
private browser
tracker blocker
web browser
privacy
internet

## Captions (200 each)
Home. The time, your favorites and your own galaxy.
Tabs that belong together are kept together.
The shield shows who a page talks to, and what was stopped.
Profiles keep your bank and your work apart, each with its own logins.
A private window that uses Tor. Everything is deleted when you close it.
Two pages next to each other.

## Copyright and trademark info (200)
Aphelion is open source. Its license is in the source code.

## Privacy policy
https://aphelionbrowser.com/privacy

## Website
https://aphelionbrowser.com

## Support contact info
https://aphelionbrowser.com/support

## Why it needs runFullTrust
Aphelion is a desktop web browser written with the classic Windows programming interfaces (Win32, Direct2D and WebView2). It needs runFullTrust to run as a normal desktop program: to draw its own window, to show web pages with WebView2, to save downloads where the user chooses, and to save logins in Windows' Credential Manager. It does not run as administrator, and it installs no services and no drivers.

## Notes for certification
Aphelion is a web browser. No account and no sign-in are needed to test it.

- It shows web pages with Microsoft Edge WebView2 (Chromium), as policy 10.2.1 asks. No other engine is used.
- The first start shows a short introduction. "Not now" or "Continue" goes to the next step. Choosing an @handle there is optional.
- Type an address or a search in the field at the top.
- Private window: Ctrl+Shift+N. The switch "Use Tor" sends only that window through the Tor network. Tor is built in, and nothing is downloaded for it as a program.
- Profiles: Settings, Profiles, New profile.
- It becomes the default browser only when the user chooses it in Windows Settings.
- Block lists are text files that are fetched once a day. New versions of Aphelion come only through the Microsoft Store.
- Extensions: the user can add extensions from the Chrome Web Store, one at a time, after seeing what each one may do. Nothing is added by itself.
- @handles: a user can choose a public name. There is no contact between users, and nobody can upload text or pictures. The rules are at https://aphelionbrowser.com/terms and every name's page has a link to report it.
- The chat in Settings, under About, goes only to the developer. It is for support.
- Removing the app removes everything it saved, except downloaded files, and what is in Windows' Credential Manager: saved logins and the key to an @handle.
