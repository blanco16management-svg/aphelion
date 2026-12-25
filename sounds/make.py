"""Cuts Aphelion's sounds out of real recordings. Nothing in here makes a sound of its own: it trims, filters, levels and fades.
  python3 make.py <folder with Patter's Packs> <folder with the Freesound files, named after their number>
Needs numpy and scipy. Where every recording comes from is in README.md."""
import glob, os, sys
import numpy as np
from scipy.io import wavfile
from scipy.signal import butter, resample_poly, sosfiltfilt
RATE = 44100
here = os.path.dirname(os.path.abspath(__file__))

def load(path):
    rate, x = wavfile.read(path)
    x = x.astype(float) / (np.iinfo(x.dtype).max if x.dtype.kind == 'i' else 1)
    x = x if x.ndim == 1 else x.mean(1)
    return x if rate == RATE else resample_poly(x, RATE // 300, rate // 300)
def only(x, low, high): return sosfiltfilt(butter(2, [low, high], 'bandpass', fs=RATE, output='sos'), x)
def cut(x, longest, out, before=0.002, quiet=0.0025):
    """From just before it begins to where nobody hears it any more."""
    e = np.abs(x); top = e.max()
    a = max(0, int(np.argmax(e > top * 0.06) - before * RATE))
    heard = np.nonzero(e > top * quiet)[0][-1]
    x = x[a:min(a + int(longest * RATE), heard + int(0.01 * RATE), len(x))].copy()
    n, m = int(0.001 * RATE), min(int(out * RATE), len(x))
    x[:n] *= np.linspace(0, 1, n); x[-m:] *= np.cos(np.linspace(0, np.pi / 2, m)) ** 2
    return x
def level(x, db):
    """Just as loud as the others: by its loudest 30 thousandths of a second, never over the top."""
    n = int(0.03 * RATE); loud = np.sqrt(np.convolve(x ** 2, np.ones(n) / n, 'same').max())
    x = x * 10 ** (db / 20) / loud
    return x * min(1, 0.89 / np.abs(x).max())
def save(name, x):
    wavfile.write(os.path.join(here, name + '.wav'), RATE, np.round(x * 32767).astype(np.int16))
    print(f'{name:16} {len(x) / RATE * 1000:5.0f} ms  peak {20 * np.log10(np.abs(x).max()):5.1f} dB')
def usual(files, n):
    """The takes that sound most like all the others of that keyboard."""
    def about(p):
        x = load(p); s = np.abs(np.fft.rfft(x, 1 << 15)) ** 2; f = np.fft.rfftfreq(1 << 15, 1 / RATE)
        return [np.log((s * f).sum() / s.sum()), 3 * s[f < 700].sum() / s.sum(), np.log(np.abs(x).max())]
    a = np.array([about(p) for p in files])
    return [files[i] for i in np.argsort(np.abs(a - np.median(a, 0)).sum(1))[:n]]

packs, free = sys.argv[1:]
sound = lambda n: load(os.path.join(free, f'{n}.wav'))
for name, pack, high in (('deep', 'lowprofile', 7000), ('soft', 'gateron', 6000), ('crisp', 'creamy', 11000)):
    for way, db in (('down', -19), ('up', -25)):
        for i, p in enumerate(usual(sorted(glob.glob(os.path.join(packs, pack, way + '-*.wav'))), 3), 1):
            save(f'{name}-{way}-{i}', level(cut(only(load(p), 90, high), 0.11, 0.03), db))
# Two wine glasses, A and then D.
a, d = cut(only(sound(255651), 300, 9000), 1.3, 0.7), cut(only(sound(255648), 300, 9000), 1.5, 0.9)
gap = int(0.12 * RATE); both = np.zeros(max(len(a), gap + len(d)))
both[:len(a)] += level(a, -24); both[gap:gap + len(d)] += level(d, -24)
save('done', level(both, -22))
save('star', level(cut(only(sound(255668), 400, 8000), 0.9, 0.5), -27))
save('ask', level(cut(only(sound(368522), 250, 4500), 0.25, 0.12), -24))
save('erase', level(cut(only(sound(343098), 200, 9000), 0.55, 0.15), -25))
# Many swishes are made by a computer. Their maker calls these two live.
save('open', level(cut(only(sound(402260), 180, 5000), 0.45, 0.2), -26))
save('close', level(cut(only(sound(402262), 150, 4000), 0.4, 0.2), -28))
