# Security

Found a way to get past something in Aphelion? Write to **hello@aphelionbrowser.com**, or open Settings, then About, then **Open chat**. The chat is end-to-end encrypted. Please don't open a public issue for it before it is repaired.

Tell which version you have, Mac or Windows, and what you did. One person makes Aphelion, so an answer can take a few days. The newest version is the one that gets repairs.

What protects you in Aphelion, and what doesn't: [aphelionbrowser.com/security](https://aphelionbrowser.com/security)

## What Tor in Aphelion does, and what it doesn't

Private windows and profiles can use Tor. It is built in (arti, the Tor Project's own code in Rust), and nothing in those windows ever falls back to your normal connection.

- Every site gets its own route, so an exit can't connect what you do on two sites. Everything in one window or profile is apart from everything in another. A new private window begins with new routes.
- The first relays are chosen with vanguards, against attacks that try to find out where somebody is.
- Pages without encryption don't open, unless you say so for that site.
- Everybody looks more alike: UTC, American English, a light page, sizes in steps, no WebGL, no WebRTC, no battery, sensors, devices, voices, keys or network details. What a page draws or plays gives each window another answer.
- The part of the engine that turns scripts into machine code is off for sites. "Block scripts" switches scripts off altogether.

What it doesn't do:

- It is not Tor Browser. Everybody with Tor Browser looks nearly the same, and few people use Aphelion. If your safety depends on it, use [Tor Browser](https://www.torproject.org/download/).
- A site can still tell a Mac from Windows, and on Windows it can find out which fonts are there.
- A site where you log in knows that it is you. A profile keeps its cookies, a private window doesn't.
- Your system may ask Apple or Microsoft about a certificate, outside of Tor. Aphelion can't switch that off everywhere.
- Requests that a page makes to other sites take the route of the site that was opened last in that window. With two pages loading at the same moment, one can take the route of the other.

Aphelion is made without the Tor Project, and the Tor Project gives no guarantee for it.

## Where to look

| | |
|---|---|
| Updates and their signatures | `src/update.rs`, `sign.mjs` |
| What a website may do, and what it can't open | `src/mac/web.rs`, `src/pc/web.rs`, `src/net.rs` |
| Aphelion's own pages | `src/pages.rs`, `src/pages/` |
| Saved logins | `src/vault.rs` |
| Tor | `src/tor.rs`, `src/socks.rs`, `src/mac/tor.rs`, `src/pages/cloak.js`. `test/win/cloak.txt` opens a page that says everything it can find out |
| Extensions | `src/ext.rs` |
| Programs that may use the browser | `src/mcp.rs`, `src/agents.rs` |

`cargo test` runs the small tests. The scripts in `test/win` and `test/mac` open the real app and use it.
