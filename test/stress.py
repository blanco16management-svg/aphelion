"""stress.py <seed>: a script of 330 random actions, far faster than a person. The same number gives the same script.
stress.py <seed> quiet: for a hidden window on somebody's own Mac. Nothing plays or fills the screen, and more of what belongs to the site:
the shield, Fix this page, the reader, profiles, groups, settings that change every page, and pages whose engine stops."""
import random, sys
r = random.Random(int(sys.argv[1]))
L = "http://127.0.0.1:8931"
pages = [f"{L}/dev", f"{L}/loud", f"{L}/", f"{L}/bad", "aphelion://newtab", "aphelion://settings", "aphelion://history", "https://example.com/", "https://en.wikipedia.org/wiki/Silence", "nowhere.invalid"]
acts = [
    (9, lambda: f"bg {r.choice(pages)}"), (6, lambda: f"new {r.choice(pages)}"), (6, lambda: f"go {r.choice(pages)}"),
    (8, lambda: f"cmd {r.choice([17, 40, 41, 51, 52, 53, 54, 59])}"), (5, lambda: f"cmd {r.choice([10, 20, 21, 14, 15, 16])}"),
    (3, lambda: "new aphelion://newtab\ncmd 5"), (2, lambda: "cmd 7"), (3, lambda: f"cmd {r.choice([22, 23, 31, 60, 30, 19])}"),
    (3, lambda: f"dev {r.choice(['elements', 'console', 'network'])}"), (2, lambda: "devjs send('dock');1"), (1, lambda: "devjs send('close');1"),
    (3, lambda: f"type {r.choice(['how', 'exam', 'wiki si', 'x'])}"), (2, lambda: "submit"), (3, lambda: "key 53"), (2, lambda: "cmd 11"), (2, lambda: "key 0 domain"),
    (5, lambda: f"hover {r.randint(20, 1000)} {r.choice([22, 59])}"), (4, lambda: f"click {r.randint(60, 900)} {r.choice([22, 59])}"),
    (3, lambda: f"click {r.randint(100, 900)} {r.randint(300, 640)}"), (3, lambda: f"drag {r.randint(60, 900)} 22 {r.randint(60, 900)} 22"), (1, lambda: "drag 640 480 800 480"),
    (3, lambda: f"size {r.randint(520, 1500)} {r.randint(420, 900)}"), (2, lambda: "js go&&go();1"), (2, lambda: f"media {r.choice(['toggle', 'next'])}"), (2, lambda: "mute"),
    (2, lambda: f"player {r.choice(['on', 'off'])}"), (2, lambda: "sleep"), (1, lambda: "shield"), (1, lambda: "press f11\nwait 0.3\npress f11"), (1, lambda: "cmd 2"), (1, lambda: "cmd 3"), (1, lambda: "erase"),
]
if sys.argv[2:] == ["quiet"]:
    pages = [f"{L}/dev", f"{L}/", f"{L}/bad", f"{L}/links", f"{L}/menu", f"{L}/popin", f"{L}/slow", "aphelion://newtab", "aphelion://settings", "aphelion://history", "aphelion://downloads", "aphelion://bookmarks", "aphelion://profile", "aphelion://cards", "aphelion://groups", "https://example.com/", "https://en.wikipedia.org/wiki/Silence", "nowhere.invalid"]
    acts = [a for a in acts if not a[1]().split()[0] in ("media", "press", "player", "mute", "js", "size", "hover", "click", "drag", "shield")]
    acts += [
        (9, lambda: "shield"), (7, lambda: "fix"), (5, lambda: "read"), (4, lambda: f"site {r.choice(['on', 'off'])}"), (3, lambda: f"vpn {r.choice(['on', 'off'])}"), (4, lambda: "cmd 28"),
        (4, lambda: f"cmd {r.choice([24, 26, 27, 28, 29, 42, 43, 44, 62, 63, 64, 66, 68, 69, 70, 71])}"), (3, lambda: f"pin {r.choice(['on', 'off'])}"), (3, lambda: "newgroup"), (2, lambda: f"group {r.choice(['', 'Blue Work', 'Red Home'])}"),
        (5, lambda: f"tap {r.randint(10, 1260)} {r.choice([22, 22, 59, r.randint(90, 760)])}"), (3, lambda: f"rclick {r.randint(200, 1000)} {r.randint(200, 640)}\nkey 53"), (3, lambda: f"drag {r.randint(60, 900)} 22 {r.randint(60, 900)} 22"),
        (4, lambda: "die"), (3, lambda: f"die {r.randint(1, 4)}"), (3, lambda: "nonet https://example.com/"), (2, lambda: f"find {r.choice(['a', 'the', 'zzz'])}"), (2, lambda: f"in {r.choice([0, 1, 2])} {r.choice(pages)}"),
        (2, lambda: "route 1 " + r.choice(["normal", "doh"])), (2, lambda: f"setfix 127.0.0.1 {r.choice([0, 1, 2])}"), (2, lambda: f"answer {r.choice([0, 1])}"), (2, lambda: "relist"), (2, lambda: f"tabs {r.choice(['', 'ex'])}"),
        (5, lambda: "set " + r.choice(["shield 0", "shield 1", "blocking strict", "blocking standard", "x_dark 1", "x_dark 0", "x_calm 1", "x_calm 0", "x_copy 1", "x_copy 0", "https 0", "https 1", "accent Gold", "accent Blue", "groups 0", "groups 1", "tint 0", "tint 1", "clean 0", "clean 1", "notify 0", "notify 1", "local 0", "local 1"])),
        (6, lambda: "js " + r.choice(["location.reload();1", "history.pushState({},'','?'+Math.random());1", "history.back();1", "document.title=Math.random();1", "location.hash=Math.random();1", "document.querySelector('a,button')?.click();1", "window.open('about:blank');1", "location='https://example.com/';1", "close();1"])),
    ]
print("size 1280 800\nwait 2")
# Hidden ones wait longer now and then: some things only go wrong on a page that has loaded.
quiet = "quiet" in sys.argv
for _ in range(180 if quiet else 330):
    print(r.choices([a[1] for a in acts], [a[0] for a in acts])[0]())
    print(f"wait {r.choice([0.0, 0.05, 0.15, 0.4, 0.9] if quiet else [0.0, 0.02, 0.05, 0.1, 0.25])}")
print("key 53\nwait 2\nwins\ndump\nshot end.png\nquit")
