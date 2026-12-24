"""Makes src/places.txt from GeoNames' cities15000.txt (https://download.geonames.org/export/dump/, CC BY 4.0).
python3 -I server/places.py cities15000.txt src/places.txt
One city per line, the largest first: name | other names the way you type them | country | latitude | longitude | time zone"""
import re, sys, unicodedata

ALONE = str.maketrans({"ł": "l", "đ": "d", "ø": "o", "ı": "i", "ß": "ss", "æ": "ae", "œ": "oe", "-": " ", "’": " ", "'": " ", ".": " ", "`": " ", "ʻ": " "})
def plain(s):
    # Like `plain` in src/weather.rs.
    s = "".join(c for c in unicodedata.normalize("NFD", s.lower()) if not unicodedata.combining(c)).translate(ALONE)
    return " ".join(s.split())

rows = []
for line in open(sys.argv[1], encoding="utf-8"):
    r = line.rstrip("\n").split("\t")
    # Not the ones that are gone.
    if r[7] in ("PPLH", "PPLQ", "PPLW", "PPLCH"): continue
    name = re.sub(r"[|,]", " ", r[1]).strip()
    own, also = plain(name), set()
    for n in [r[2], *r[3].split(",")]:
        # Airport codes, and what isn't written with these letters.
        if re.fullmatch(r"[A-Z]{2,4}", n) and n != "NYC": continue
        # A small letter first is another alphabet spelled out by a machine, which nobody types.
        if not n[:1].isupper(): continue
        p = plain(n)
        if len(p) > 2 and re.fullmatch(r"[a-z][a-z ]*", p) and not own.startswith(p): also.add(p)
    # A name that another one begins with is found through that one.
    keep = sorted(a for a in also if not any(b != a and b.startswith(a) for b in also))
    rows.append((-int(r[14] or 0), name, f"{name}|{','.join(keep)}|{r[8]}|{float(r[4]):.2f}|{float(r[5]):.2f}|{r[17]}"))
rows.sort()
open(sys.argv[2], "w", encoding="utf-8").write("".join(r[2] + "\n" for r in rows))
print(len(rows), "cities")
