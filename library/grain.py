"""Works out each film's grain for Lysbord Korn (grain/src/films.json) from Spectral Film LUT 0.20.1 (MIT, by Jan Lohse).

    pip install spectral_film_lut==0.20.1
    python library/grain.py

The package holds the granularity from the makers' data sheets: how much the density of each dye layer varies, against its density. Here a
grey scale goes through the film and the paper it is copied on. For each tone the grain of each layer is followed to the red, green and blue
of the finished picture. The shape of the grain (its noise-power spectrum) is in grain/src/grain.rs.
"""
import json, pathlib, re
import numpy as np
from spectral_film_lut.core.utils import film_conversion, multi_channel_interp
from spectral_film_lut.data.film_loader import load_filmstocks

HERE = pathlib.Path(__file__).parent
SKIP = re.compile(r"(Dev \d+|Alt|alt\.|High|Low)$")          # other developments of the same film, as in generate.py
PERIOD = {"Kodak 5247": "Kodak 5381", "Kodak 5248": "Kodak 5381", "Kodak 5250": "Kodak 5381", "Kodak 5247 II": "Kodak 5383", "Kodak EXR 200T 5293": "Kodak 5384", "Kodak EXR 100T 5248": "Kodak EXR 5386"}
WHITE = np.array([0.95046, 1.0, 1.08906])                    # D65
STEPS, LUMA = 33, np.array([.2126, .7152, .0722])
films = load_filmstocks(lambda *a: None)
grey = lambda stops: (0.18 * 2.0 ** stops[:, None] * WHITE)[None, None].astype(np.float32)
opts = dict(input_colorspace=None, gamma_func="sRGB", output_gamut="Rec. 709", adx_coding=False)

def finished(d, film, paper):
    t = film_conversion(d.astype(np.float32), film, paper, mode="print", **opts)
    t = t.reshape(-1, t.shape[-1])
    return np.repeat(t, 3, -1) if t.shape[-1] == 1 else t

out = []
for name, f in films.items():
    if f.stage != "camera" or SKIP.search(name): continue
    if getattr(f, "grain_curve", None) is None: print("no granularity:", name); continue
    mono, cine = f.density_measure == "bw", f.medium.lower() == "cine"
    paper = films["Kodak Polymax Fine-Art Paper Grade 2"] if mono else None if f.film_type == "positive" else films[PERIOD.get(name, "Kodak Vision 2383" if cine else "Kodak Portra Endura Paper")]
    n = 1 if mono else 3
    d = film_conversion(grey(np.linspace(-9, 9, 181)), f, None, mode="negative", **opts)[..., :n]
    base = finished(d, f, paper)
    # the grain of each layer as density, for one pixel per mm; it grows with the pixels per mm (Selwyn)
    sigma = multi_channel_interp(np.ascontiguousarray(d), f.get_grain_curve(scale=1.0, std_div=1.0, adx=False)).reshape(-1, n)
    m = np.zeros((len(base), 3, 3))
    for k in range(n):
        step = np.zeros(n); step[k] = 0.01
        m[:, :, k] = (finished(d + step, f, paper) - finished(d - step, f, paper)) / 0.02 * sigma[:, k:k + 1]
    tone = base @ LUMA
    order = np.argsort(tone); tone, m = tone[order], m[order]
    keep = np.concatenate([[True], np.diff(np.maximum.accumulate(tone)) > 1e-5]); tone, m = tone[keep], m[keep]
    at = np.linspace(0, 1, STEPS)
    table = np.stack([np.interp(at, tone, m[:, i // 3, i % 3]) for i in range(9)], -1) * 100        # for 100 pixels per mm
    out.append({"name": name, "mono": mono, "width": 24.9 if cine else 36.0, "tone": [[round(float(v), 4) + 0.0 for v in r] for r in table]})
    y = np.sqrt(((LUMA @ table.reshape(-1, 3, 3)) ** 2).sum(-1))
    print(f"{name:42} rms {f.rms:5} out {tone.min():.2f}-{tone.max():.2f} luma grain at 100 px/mm: .1 {y[3]:.4f} .3 {y[10]:.4f} .5 {y[16]:.4f} .7 {y[22]:.4f} .9 {y[29]:.4f} | R/G/B .5", np.sqrt((table[16].reshape(3, 3) ** 2).sum(-1)).round(3))
out.sort(key=lambda x: (x["mono"], x["name"]))
(HERE.parent / "grain/src/films.json").write_text("[\n" + ",\n".join(json.dumps(x, separators=(",", ":")) for x in out) + "\n]\n")
print(len(out), "films")
