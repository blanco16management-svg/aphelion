"""stress.py <seed>: a script of 330 random actions, far faster than a person. The same number gives the same script."""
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
print("size 1280 800\nwait 2")
for _ in range(330):
    print(r.choices([a[1] for a in acts], [a[0] for a in acts])[0]())
    print(f"wait {r.choice([0.0, 0.02, 0.05, 0.1, 0.25])}")
print("key 53\nwait 2\nwins\ndump\nshot end.png\nquit")
