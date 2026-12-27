"""Cuts the smallest sounds: the light that closes around an address, a switch, and a step on a slider. Like make.py it only trims, filters,
levels and fades. It needs ffmpeg and nothing else.
  python3 small.py <the Freesound files, named after their number>"""
import array, math, os, subprocess, sys, wave
RATE = 44100
here = os.path.dirname(os.path.abspath(__file__))
def cut(number, at, longest, low, high, db, name):
    """What is heard from `at` on, between `low` and `high`, as loud as `db` says in its loudest 30 thousandths of a second."""
    path = next(p for p in (os.path.join(sys.argv[1], f'{number}.{e}') for e in ('wav', 'ogg', 'mp3', 'flac')) if os.path.exists(p))
    raw = subprocess.run(['ffmpeg', '-v', 'error', '-i', path, '-ac', '1', '-ar', str(RATE), '-af', f'highpass=f={low},lowpass=f={high}', '-f', 'f32le', '-'], capture_output=True, check=True).stdout
    x = array.array('f'); x.frombytes(raw)
    x = x[max(0, int(at * RATE)):int((at + longest + .06) * RATE)]
    top = max(map(abs, x)); a = max(0, next(i for i, v in enumerate(x) if abs(v) > top * .06) - int(.002 * RATE))
    x = list(x[a:a + int(longest * RATE)])
    n, m = int(.001 * RATE), int(longest * .45 * RATE)
    for i in range(n): x[i] *= i / n
    for i in range(m): x[len(x) - m + i] *= math.cos(math.pi / 2 * (i + 1) / m) ** 2
    w = int(.03 * RATE); s = sum(v * v for v in x[:w]); loud = s
    for i in range(w, len(x)): s += x[i] ** 2 - x[i - w] ** 2; loud = max(loud, s)
    k = 10 ** (db / 20) / math.sqrt(loud / w); k = min(k, .89 / max(map(abs, x)))
    with wave.open(os.path.join(here, name + '.wav'), 'wb') as f:
        f.setnchannels(1); f.setsampwidth(2); f.setframerate(RATE); f.writeframes(array.array('h', (round(v * k * 32767) for v in x)).tobytes())
    print(f'{name:8} {len(x) / RATE * 1000:4.0f} ms  peak {20 * math.log10(max(map(abs, x)) * k):5.1f} dB')
# A small case that its magnets pull shut.
cut(835523, 0, .10, 160, 3800, -27, 'meet')
# One light switch, on and off again.
cut(718692, .42, .09, 160, 5200, -25, 'on')
cut(718692, 1.51, .09, 160, 4200, -27, 'off')
# Two magnets of a toy, click by click.
cut(857285, .06, .06, 200, 4500, -31, 'notch')
