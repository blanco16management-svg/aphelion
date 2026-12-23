# App Store texts

Everything to paste into App Store Connect. The number after each heading is Apple's limit.

## Name (30)
Aphelion Browser

## Subtitle (30)
Blocks ads and trackers

## Promotional text (170)
A calm browser that blocks ads and trackers from the first page. No account, no statistics, no server. Free and open source.

## Keywords (100)
adblock,private,web,privacy,incognito,search,tabs,open source,fast,dark,safe,internet,cookies

## Description (4000)
Aphelion is a browser that blocks ads and trackers from the first page you open. It is free, it is open source, and it knows nothing about you.

BLOCKS ADS AND TRACKERS
The well-known EasyList and EasyPrivacy lists are built in and turned on from the start. If a page doesn't work, you can turn blocking off for that site.

PRIVATE TABS
History and logins are not saved, and everything is deleted when you close them. Lock them with Face ID, and it is asked for every time you open them.

ONE BAR, IN REACH OF YOUR THUMB
Search and type addresses at the bottom of the screen. Swipe the bar sideways to change tabs. Swipe it up to see all of them.

TABS IN GROUPS
Put tabs that belong together in a group, drag them into the order you like, and search among them.

A HOME SCREEN WITH NOTHING TO SELL
No news, no ads, no suggestions from sponsors. Only your favorites, and a galaxy you can spin with your finger.

WIDGETS
Search, open a new tab or a private tab from your Home Screen, Lock Screen or Control Center. Or just have the galaxy there.

YOUR SEARCH ENGINE
Choose between Google, DuckDuckGo, Brave Search, Startpage, Ecosia and Bing.

NOTHING IS COLLECTED
There is no account, no statistics and no server. History and tabs stay on your iPhone.

OPEN SOURCE
Anyone can read the code and check what it does.

## What's new (4000)
The first version.

## Links
- Support: https://github.com/blanco16management-svg/aphelion/issues
- Marketing: https://github.com/blanco16management-svg/aphelion
- Privacy policy: https://github.com/blanco16management-svg/aphelion/blob/main/PRIVACY.md

## Answers
| Question | Answer |
| --- | --- |
| Category | Utilities. Second: Productivity |
| Price | Free, no purchases inside |
| Privacy | Data Not Collected |
| Encryption | Only what the system has, so no papers are needed (already set in the app) |
| Age | "Unrestricted Web Access": yes. Everything else: none. Apple then gives it 16+ |
| Third-party content | The app shows web pages the user opens. The block lists are used under CC BY-SA 3.0, with credit in Settings, Licenses |
| Sign-in for the reviewer | Not needed |

## Note to the reviewer (4000)
Aphelion is a web browser built on WKWebView. No account is needed.

- The first screen is a short introduction. "Skip" at the top right jumps over each step.
- Type an address or a search in the bar at the bottom.
- Widgets and Control Center buttons only open the app. They read nothing from it.
- Private tabs: open the tab overview with the number at the bottom right, then "Private".
- Blocking uses WKContentRuleList with rules that come with the app. No code is downloaded.
- Camera, microphone and location are only used when a site asks and the user allows it.

## Pictures
Six pictures with one galaxy across all of them, so upload all six and keep the order. `store/` has 1320 x 2868 for the 6.9-inch iPhone, `store/6.3-inch/` has 1206 x 2622. Apple scales them for the other sizes.

| Picture | Says |
| --- | --- |
| `1-home.png` | Blocks ads and trackers |
| `2-blocked.png` | See what was blocked |
| `3-tabs.png` | Put tabs in groups |
| `4-private.png` | Lock your private tabs |
| `5-setup.png` | Set up in a minute |
| `6-lock-screen.png` | On your Lock Screen |

The screens are real, and so is the number of blocked trackers in the second one. The pages shown are Wikipedia (CC BY-SA), OpenStreetMap (© OpenStreetMap contributors) and NASA. NASA's logo is left out on purpose, because it may not be used in advertising.

To draw them again: `tools/store/make.sh`. The words and the angles are at the top of `tools/store/main.swift`. The pictures from before are in `store/old/`.
