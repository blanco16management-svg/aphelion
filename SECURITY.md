# Security

Found a way to get past something in Aphelion? Write to **hello@aphelionbrowser.com**, or open Settings, then About, then **Open chat**. The chat is end-to-end encrypted. Please don't open a public issue for it before it is repaired.

Tell which version you have, Mac or Windows, and what you did. One person makes Aphelion, so an answer can take a few days. The newest version is the one that gets repairs.

What protects you in Aphelion, and what doesn't: [aphelionbrowser.com/security](https://aphelionbrowser.com/security)

## Where to look

| | |
|---|---|
| Updates and their signatures | `src/update.rs`, `sign.mjs` |
| What a website may do, and what it can't open | `src/mac/web.rs`, `src/pc/web.rs`, `src/net.rs` |
| Aphelion's own pages | `src/pages.rs`, `src/pages/` |
| Saved logins | `src/vault.rs` |
| Tor | `src/tor.rs`, `src/socks.rs` |
| Extensions | `src/ext.rs` |
| Programs that may use the browser | `src/mcp.rs`, `src/agents.rs` |

`cargo test` runs the small tests. The scripts in `test/win` and `test/mac` open the real app and use it.
