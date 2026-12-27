# Privacy policy

This is the policy for Aphelion on iPhone, Mac and Windows. Last changed: December 27, 2026.

**What you do in Aphelion is not collected.** You need no account, and there are no statistics. Aphelion for Mac and Windows has a small server for three things you can choose to use: an @handle, the weather, and reports when Aphelion closed by itself. If you use none of them, it hears nothing from you. This page says exactly what it keeps.

## @handles and invites, on Mac and Windows

An @handle is your name in Aphelion, like @nova. You can choose one in the setup or in Settings. You never have to. It takes no email, no password and no real name.

If you choose one, the server keeps this:

| What | Why |
| --- | --- |
| Your @handle | So that nobody else can have it |
| Your member number | It is shown with your name |
| How many friends you invited | It unlocks short names, and is shown on your page from the first friend on. The server doesn't keep who they are, or who invited you |
| The month you joined | You see it on your own profile page. It isn't on your public page |
| Your picture, if you choose one | It is shown on your page. The server keeps which of Aphelion's own pictures it is. You can't upload one |
| The badges you switch on | They are shown on your page. All of them are off until you switch them on |
| Your type in Aphelion Wrapped, like Night owl, if you switch on that badge | It is shown on your page. When you switch the badge off, it is erased from the server. Nothing else from Wrapped goes there |
| If you used a rare code: that you did, and which code it was | A rare code gives a short name and a mark, and works once. The person behind Aphelion makes them, and can see which @handle used which |
| A hash of your recovery code, and a hash of a secret key for each computer you use the name on, with the time it was added | To know that the name is yours. The code and the keys themselves can't be read from it |
| A hash made from your computer's own number | So that one computer counts as one invited friend. It is kept apart from your name, and doesn't say whose it is |

**Anyone can see** your @handle, your member number, how many friends you invited and whether your name is rare, at aphelionbrowser.com/ followed by your name. If you chose a picture or switched on badges, anyone can see those there too, and your Wrapped type if you show it. The page asks search engines not to list it.

The key and the recovery code are kept in the Mac keychain or in Windows Credential Manager.

Aphelion contacts the server when you choose, change or look up an @handle, when you change your picture or your badges, when you type a friend's @handle or a rare code, when you open your profile page, and at most once a day from the home screen to see how many friends have come. If you have no @handle and aren't choosing one, none of this happens.

When you delete your @handle on your profile page, everything in the list above that belongs to it is erased from the server at once: your name, number, invites, picture, badges, Wrapped type and keys. Your public page is gone too. A rare code you used stays used, but no longer says by whom. The hash from your computer's number stays, because it isn't tied to your name, and without it one computer could count again and again.

The server runs at Cloudflare. It sees your IP address when Aphelion contacts it, uses it for a minute to stop floods of requests, and doesn't keep it. If the Everyday profile uses Tor, the server sees Tor instead.

## Weather, on Mac and Windows

The weather is off until you turn it on. You type your city, and Aphelion finds it in a list on your computer. It never asks where you are.

Aphelion then asks its server for the forecast at that place, to within about a kilometer, when the home screen or a widget shows it. The server gets the forecast from the Norwegian weather service (MET Norway), which sees the place but not who asks. The server keeps the forecast for up to two hours, and not who wanted it.

## Widgets on the Mac desktop

They show the city, the forecast and the countdowns you chose in Aphelion. Aphelion leaves those in a folder on your Mac that only it and its widgets use. The weather widget asks Aphelion's server for the forecast itself, but not when the Everyday profile uses Tor or encrypted lookups. Then it shows the last one Aphelion got.

## What stays on your device

- History, tabs, bookmarks or favorites, downloads and settings are kept on your device. If you back it up, the backup may include them.
- On Mac, saved logins go in the keychain. On Windows, they go in Credential Manager, and stay there if you remove Aphelion. Delete them in Settings first if you don't want that. On iPhone, Aphelion doesn't save passwords.
- On Mac and Windows, Aphelion Wrapped is counted on your computer: pages, searches, sites, songs and a few other numbers, by the hour. Private windows and Tor are never in it. It is deleted together with your history, and a year is kept until the end of February after it.
- If you choose your own background picture or a countdown for the home screen, they are kept on your computer too.
- Private windows and private tabs don't save history or logins. Everything is deleted when you close them. Files you download stay.
- On Mac and Windows, Aphelion can delete old history by itself, after a day, a week or a month. That is off until you choose it in Settings.
- In Settings you can delete your history and what sites have saved. On Mac and Windows, the shield can also delete what one site has saved.

## What goes out

The sites you open, and the companies they work with, see your request the way they do in any browser. That includes your IP address, unless you use Tor. Aphelion stops many requests to ads and trackers, but not all of them.

Aphelion doesn't tell websites that it is Aphelion. The only exception is its own website, aphelionbrowser.com: there it says hello, so the page can say it back. That is one word, with nothing about you, and it never happens in private windows or through Tor.

When you search, your words go to the search engine you chose.

On the pages where you sign in to Google, Microsoft or Apple, Aphelion for Mac and Windows blocks nothing and changes nothing, because they turn away browsers that do. It only offers to save the password. The Global Privacy Control signal isn't sent there either.

**On iPhone**, Aphelion contacts nobody else by itself. The block lists come with the app.

**On Mac and Windows**, Aphelion also fetches these by itself:

| What | From | When |
| --- | --- | --- |
| Block lists | easylist.to and ublockorigin.github.io | Once a day |
| A new version of Aphelion | Aphelion's own website (aphelionbrowser.com). Up to version 2.2.1: GitHub | Every six hours while Aphelion is open. You can turn it off. The version from the Microsoft Store doesn't do this: the Store updates it |
| Icons and covers | The sites you visit or save as favorites | When they are shown |
| The Tor network | Tor's own servers | When you choose Tor |
| The addresses of sites | Quad9, Mullvad or Cloudflare | Only in profiles with encrypted lookups |
| Does the internet work? | A page at Apple (captive.apple.com) on Mac or at Microsoft (www.msftconnecttest.com) on Windows, and an address at Cloudflare (1.1.1.1) | When a page doesn't load, and every second or two while the page "You're offline" is open, so the site you wanted can open by itself. Never through Tor or in profiles with encrypted lookups. They aren't told which site you wanted |
| The speed test | Apple (mensura.cdn-apple.com) and Cloudflare (speed.cloudflare.com) | Only when you start it. It gets and sends test files, and never goes through Tor. The results are kept on your computer |
| Optimize in the speed test | Quad9, Mullvad and Cloudflare | Only when you press it. It asks them for the addresses of a few well-known sites to see who is fastest. They aren't told which sites you visit |
| @handles and weather | Aphelion's own server (api.aphelionbrowser.com) | Only if you use them, as it says above |
| A report when Aphelion closed by itself | Aphelion's own server (aphelionbrowser.com) | Only when you press Send report. It says the version, Mac or Windows, and the place in the code where it stopped. It has nothing about you, your websites or what you typed, and the server doesn't keep your IP address |
| Extensions you added | Google (clients2.google.com) | When you add one, and once a day for new versions. Google sees which ones you have. You can turn the daily check off |

They see your IP address, like any site does. Except for your @handle on Aphelion's own server, Aphelion doesn't tell them who you are.

## Extensions

The extensions that come with Aphelion on Mac and Windows work on your computer and send nothing to anyone. Read aloud only uses voices that are on your computer. What you type into Write like a human goes nowhere but into the page you choose.

You can also add extensions from the Chrome Web Store. Others make those, and Aphelion can't promise what they do with what they see. Before one is added, you see what it may do. In private windows they are off until you allow them, and they stay out of pages that go through Tor.

## AI agents on Mac and Windows

If you connect an AI agent to Aphelion, it can search the web and read public pages. Nothing happens until you connect one yourself.

- What the agent searches for goes to DuckDuckGo, and to Bing (Microsoft) when DuckDuckGo doesn't answer. The sites it reads see your IP address, as with any visit.
- It works in a private space of its own. It can't use your logins, cookies, history or tabs, and it can't reach your computer or your network. Everything a site saves there is deleted when the agent is done.
- What it reads goes to the agent, on your computer. What the agent does with it is up to the company that makes it.

## Dangerous sites

The web engine comes from Apple on iPhone and Mac, and from Microsoft on Windows. It can check addresses against a list of dangerous sites. Apple or Microsoft decides how that works.

- iPhone: on in normal tabs, off in private tabs.
- Mac: on, except in windows and profiles that use Tor.
- Windows: on, except in private windows, profiles that use Tor and pages that an AI agent reads.

## Camera, microphone and location

A site can only use them if you allow it. Aphelion itself doesn't use them. On Mac and Windows, private windows never give away your location.

## Music on the home screen

On Mac and Windows, the home screen, the player and the music journey can move with the music in your tabs. To do that, Aphelion listens to the sound its own pages play, and only while you can see one of the three. It works out how loud it is, the beat, the tempo, the key and the notes. The sound itself is never saved or sent. It doesn't use the microphone and doesn't hear other apps.

- Mac: off until you turn it on. macOS then asks for permission.
- Windows: on. You can turn it off in Settings, under Home screen.

## Private windows on Mac and Windows

- They can't be seen in screenshots or when you share your screen. You can turn that off in Settings.
- They make your computer harder to recognize, by giving sites slightly different answers each time.
- Aphelion asks before it opens a site without a secure connection.

## Face ID, Touch ID and Windows Hello

They can lock private windows and tabs, if you turn that on. Your device does the check and only answers yes or no.

## Children

Aphelion can open any site on the web. It has no parental controls of its own.

## Changes and questions

If this policy changes, the new text is put here, with the day at the top. Ask questions at hello@aphelionbrowser.com.
