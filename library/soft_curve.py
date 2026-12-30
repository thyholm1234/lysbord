"""The soft base curve in every camera profile of Lysbord.

    python library/soft_curve.py            # gives it to each profile in web/profiles that does not have it yet

LightCraft's default curve under a camera profile is white at the sensor's white and black 6.5 stops below middle
grey; a profile with a straight line for a curve (most of RawTherapee's) has no tone curve at all and clips hard. This
one is LightCraft's default from 2.5 stops below middle grey to 0.8 above, where the film looks expect it, and eases
off on both sides like film: detail stays apart to about 4 stops above grey. LightCraft rolls it off further by itself
when Exposure pushes light past the sensor's white. DEFAULT: `cargo run --release --example chain` in engine/.
The profile gets a new name and file name, so LightCraft does not take it for one imported before.
"""
import json, struct
from pathlib import Path
import numpy as np

OUT = Path(__file__).parent.parent / 'web/profiles'
STOPS, DEFAULT = np.loadtxt(Path(__file__).parent / 'default_curve.txt', usecols=(0, 2)).T
END = ' Lysbord'

def soft(light):
    x = np.log2(np.maximum(light, 1e-9) / .18); a, white, b, black = .8, 2.35, -2.5, -6.
    x = np.where(x > a, a + (white - a) * (1 - np.exp(-np.maximum(x - a, 0) / (white - a))), np.where(x < b, b + (black - b) * (1 - np.exp(-np.minimum(x - b, 0) / (black - b))), x))
    return np.interp(x, STOPS, DEFAULT)
X = 2. ** np.linspace(-12, 0, 32)            # the points LightCraft reads
POINTS = np.r_[0, 0, np.c_[X, soft(X)].ravel()]
TAG = (50940, 11, POINTS)

def rewrite(b, name):
    """The DCP `b` with the curve and a new ProfileName; every other tag as it was."""
    o, = struct.unpack('<I', b[4:8]); n, = struct.unpack('<H', b[o:o + 2]); size = {1: 1, 2: 1, 3: 2, 4: 4, 5: 8, 7: 1, 9: 4, 10: 8, 11: 4, 12: 8}; tags = {}
    for i in range(n):
        t, k, c, v = struct.unpack('<HHII', b[o + 2 + 12 * i:o + 14 + 12 * i]); s = size[k] * c
        tags[t] = (k, c, b[v:v + s] if s > 4 else b[o + 10 + 12 * i:o + 10 + 12 * i + s])
    tags[50936] = (2, len(name.encode()) + 1, name.encode() + b'\0'); tags[50940] = (11, len(POINTS), struct.pack(f'<{len(POINTS)}f', *POINTS))
    at = 8 + 2 + 12 * len(tags) + 4; head = blob = b''
    for t, (k, c, raw) in sorted(tags.items()):
        if len(raw) <= 4: head += struct.pack('<HHI', t, k, c) + raw.ljust(4, b'\0')
        else: head += struct.pack('<HHII', t, k, c, at + len(blob)); blob += raw.ljust(len(raw) + 3 & ~3, b'\0')
    return b'IIRC' + struct.pack('<IH', 8, len(tags)) + head + b'\0\0\0\0' + blob

def main():
    index = json.loads((OUT / 'index.json').read_text())
    for c in index:
        old = OUT / c['file']
        if old.stem.endswith(END): continue
        new = OUT / f'{old.stem}{END}.dcp'; new.write_bytes(rewrite(old.read_bytes(), new.stem)); old.unlink()
        c['file'] = new.name; c['profile'] += END.lower().replace(' ', '-')
    (OUT / 'index.json').write_text(json.dumps(index, ensure_ascii=False, indent=0) + '\n'); print(len(index), 'profiler')
if __name__ == '__main__': main()
