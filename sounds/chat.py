"""The two sounds of the chat, put together from recordings that are already here: words leave (a key, a swish that rises, the edge of a glass)
and words arrive (claves and a wine glass, two notes that go up). Nothing is made by a computer; it is only bent, filtered, leveled and faded.
  python3 chat.py [a folder for the iPhone's copies]"""
import array, math, os, subprocess, sys, wave
RATE = 44100
here = os.path.dirname(os.path.abspath(__file__))
def read(name):
    with wave.open(os.path.join(here, name + '.wav')) as f: x = array.array('h'); x.frombytes(f.readframes(f.getnframes())); return [v / 32768 for v in x]
def bend(x, a, b=None):
    """Plays it faster or slower, from speed a to speed b, so its pitch glides."""
    b = b or a; out = []; at = 0.0
    while at < len(x) - 3:
        i = int(at); t = at - i; p0, p1, p2, p3 = x[max(0, i - 1)], x[i], x[i + 1], x[i + 2]
        out.append(p1 + .5 * t * (p2 - p0 + t * (2 * p0 - 5 * p1 + 4 * p2 - p3 + t * (3 * (p1 - p2) + p3 - p0)))); at += a + (b - a) * at / len(x)
    return out
def low(x, hz, times=1):
    k = 1 - math.exp(-2 * math.pi * hz / RATE)
    for _ in range(times):
        y = 0.0; o = []
        for v in x: y += k * (v - y); o.append(y)
        x = o
    return x
def high(x, hz): return [v - l for v, l in zip(x, low(x, hz))]
def shape(x, rise, fall, power=2.0):
    """Fades in over `rise` and out over `fall` seconds."""
    n, m = max(1, int(rise * RATE)), max(1, int(min(fall * RATE, len(x)))); x = list(x)
    for i in range(min(n, len(x))): x[i] *= (1 - math.cos(math.pi * i / n)) / 2
    for i in range(m): x[len(x) - m + i] *= math.cos(math.pi / 2 * (i + 1) / m) ** power
    return x
def loud(x): w = int(.03 * RATE); s = [0.0]; [s.append(s[-1] + v * v) for v in x + [0.0] * w]; return math.sqrt(max(s[i + w] - s[i] for i in range(len(x))) / w)
def level(x, db): k = 10 ** (db / 20) / loud(x); return [v * k for v in x]
def mix(*parts):
    n = max(int(at * RATE) + len(x) for at, x in parts); o = [0.0] * n
    for at, x in parts:
        a = int(at * RATE)
        for i, v in enumerate(x): o[a + i] += v
    return o
def save(x, name, db):
    x = shape(level(x, db), .0008, .03); top = max(map(abs, x)); x = [v * min(1, .7 / top) for v in x]
    path = os.path.join(here, name + '.wav')
    with wave.open(path, 'wb') as f: f.setnchannels(1); f.setsampwidth(2); f.setframerate(RATE); f.writeframes(array.array('h', (round(v * 32767) for v in x)).tobytes())
    if len(sys.argv) > 1: subprocess.run(['afconvert', '-f', 'caff', '-d', 'LEI16', path, os.path.join(sys.argv[1], name + '.caf')], check=True)
    print(f'{name:5} {len(x) / RATE * 1000:4.0f} ms  loudest {20 * math.log10(loud(x)):5.1f} dB  peak {20 * math.log10(max(map(abs, x))):5.1f} dB')
glass, wood, key, air = read('star'), read('ask'), read('soft-up-2'), read('close')
# Words leave: the key gives, air rushes up behind it, and the glass is only touched when they are away.
save(mix((0, level(low(key, 2600, 2), -25)), (.012, level(shape(high(low(bend(air, .95, 2.3), 5200), 380), .03, .09), -27)), (.088, level(shape(bend(glass, 1.19)[:int(.26 * RATE)], .001, .24), -33))), 'sent', -25)
# Words arrive: two drops, a fourth apart, wood for the touch and glass for the tone.
def drop(speed, db): return mix((0, level(shape(low(bend(wood, speed * 1.02), 2400, 2), .0006, .07), db)), (.001, level(shape(low(bend(glass, speed), 4200)[:int(.42 * RATE)], .002, .38), db - 2.5)))
save(mix((0, drop(.561, -26)), (.092, drop(.749, -25))), 'got', -25)
