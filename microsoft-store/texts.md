# Microsoft Store texts

Everything to paste into Partner Center. Easier: open `page.html`, where each text has a Copy button.
The number after each heading is Microsoft's limit. After a change here, run `node microsoft-store/pictures/make.mjs page`.

## Product name (256)
Aphelion

## Short description (270)
A fast, calm browser that blocks ads and trackers from the first page. Profiles with their own logins, private windows with Tor, and a galaxy on your home screen. Free, no account, open source.

## Description (10000)
Aphelion is a browser that blocks ads and trackers from the first page you open. It is free, it is open source, and it knows nothing about you. It shows web pages with Microsoft Edge WebView2, which is part of Windows 11 and of most computers with Windows 10.

BLOCKS ADS AND TRACKERS
Well-known block lists are built in and turned on from the start. The shield in the address bar shows which companies a page talks to and how many requests were stopped.

FIX THIS PAGE
When a site doesn't work, one click makes Aphelion step back there and load it again. It asks if that helped, and you can undo it.

PROFILES IN ONE WINDOW
Keep your bank or your work apart from everything else, with logins of its own. Tell Aphelion which sites belong there, and they open there by themselves.

PRIVATE WINDOWS, WITH TOR IF YOU WANT
History and logins are not saved, and everything is deleted when you close the window. Turn on Tor to hide your location from the sites you visit. If Tor can't connect, pages wait. They never use your own connection instead.

A HOME SCREEN WITH NOTHING TO SELL
No news, no ads, no suggestions from sponsors. Only the time, your favorites, a search field, and a galaxy you can turn with the mouse. It moves with your music.

TABS THAT TIDY THEMSELVES
Tabs from the same site are grouped. Put two pages next to each other, or list all your tabs and search in them.

READ WITHOUT THE CLUTTER
Reader shows only the article, in your size, on white, sepia or black. Videos can pop out into a small window that stays on top.

LOGINS STAY ON YOUR COMPUTER
Aphelion saves them in Windows' Credential Manager, not in a file and not on a server. You can lock private windows with Windows Hello.

MADE FOR DEVELOPERS TOO
Elements, console, network, sources, storage and a page report, in tools made for Aphelion.

NOTHING IS COLLECTED
There is no account, no statistics and no server. History and tabs stay on your computer. Anyone can read the code and check what it does.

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
Developer tools for elements, console, network and storage
Choose between six search engines
No account, no statistics, no server

## Search terms (7)
browser
ad blocker
private browser
tracker blocker
web browser
privacy
internet

## Captions (200 each)
Home. The time, your favorites and a galaxy you can turn.
Pages open without ads, and tabs from one site are kept together.
The shield shows who a page talks to, and what was stopped.
Profiles keep your bank and your work apart, each with its own logins.
A private window that uses Tor. Everything is deleted when you close it.
Setting up takes a minute. Your galaxy grows with every step.

## Copyright and trademark info (200)
Aphelion is open source. Its license is in the source code.

## Privacy policy
https://github.com/blanco16management-svg/aphelion/blob/main/PRIVACY.md

## Website
https://github.com/blanco16management-svg/aphelion

## Support contact info
https://github.com/blanco16management-svg/aphelion/issues

## Why it needs runFullTrust
Aphelion is a desktop web browser written with the classic Windows programming interfaces (Win32, Direct2D and WebView2). It needs runFullTrust to run as a normal desktop program: to draw its own window, to show web pages with WebView2, to save downloads where the user chooses, and to save logins in Windows' Credential Manager. It does not run as administrator, and it installs no services and no drivers.

## Notes for certification
Aphelion is a web browser. No account and no sign-in are needed to test it.

- It shows web pages with Microsoft Edge WebView2 (Chromium), as policy 10.2.1 asks. No other engine is used.
- The first start shows a short introduction. "Not now" or "Continue" goes to the next step.
- Type an address or a search in the field at the top.
- Private window: Ctrl+Shift+N. The switch "Use Tor" sends only that window through the Tor network. Tor is built in, and nothing is downloaded for it as a program.
- Profiles: Settings, Profiles, New profile.
- It becomes the default browser only when the user chooses it in Windows Settings.
- Block lists are text files that are fetched once a day. No program code is downloaded. New versions come only through the Microsoft Store.
- Removing the app removes everything it saved, except downloaded files and saved logins, which stay in Windows' Credential Manager.
