# Block lists

Aphelion reads these lists and updates them once a day from their own sites. They belong to the people who keep them:

| File | From | License |
| --- | --- | --- |
| `easylist.txt`, `easyprivacy.txt` | [EasyList](https://easylist.to) | GPL-3.0 or CC BY-SA 3.0 |
| `ublock-filters.txt`, `ublock-quick.txt`, `ublock-unbreak.txt` | [uBlock Origin](https://github.com/uBlockOrigin/uAssets) | GPL-3.0 |
| `brave-unbreak.txt` | [Brave](https://github.com/brave/adblock-lists) | MPL-2.0 |
| `aphelion.txt` | Aphelion's own rules, for what the others leave | GPL-3.0 |

A computer also gets the lists for its own languages, two at most, for ads that only one country sees. They are not in this folder: Aphelion fetches them from where they are kept, and `LOCAL` in `src/block.rs` says where that is. Which list goes with which language comes from uBlock Origin. Every list has its own license, written at its top or beside it.
