"""Generates the film library from Spectral Film LUT (https://github.com/JanLohse/spectral_film_lut, MIT).

    pip install spectral_film_lut==0.20.1
    git clone https://github.com/DhaliwalX/fotufilm-engine films/fotufilm-engine
    git clone https://github.com/andreavolpato/spektrafilm films/spektrafilm
    git clone https://github.com/noahhaasis/negs films/negs
    python library/generate.py films

The three clones hold the data for the films in more_films.py. Only their JSON files are read, none of their code is run.

A photo is already developed: its tones carry a display curve. Film wants scene light. So every grid colour is
first taken back to scene light through the inverse of LightCraft's default tone curve (scene33.f32, written by
`cargo run --example untone`), exposed so that middle grey stays middle grey, and then sent through negative and print.
Writes web/library/luts/<id>.bin.gz (33³ × RGB, uint16 LE, red fastest, delta coded) and web/library/looks.json.
"""
import gzip, json, pathlib, re, sys
import numpy as np
from spectral_film_lut.core.utils import film_conversion
from spectral_film_lut.data.film_loader import load_filmstocks
from spectral_film_lut.film_spectral import FilmSpectral
import classics, colours, more_films

HERE = pathlib.Path(__file__).parent
OUT = HERE.parent / "web" / "library"
N = 33
films = load_filmstocks(lambda *a: None)
source = {}
for name, data in [*more_films.fotufilm(pathlib.Path(sys.argv[1]) / "fotufilm-engine"), *more_films.spektrafilm(pathlib.Path(sys.argv[1]) / "spektrafilm"), *more_films.negs(pathlib.Path(sys.argv[1]) / "negs")]:
    films[data.name] = FilmSpectral(data, gray_value=None); source[data.name] = name
classics.add(films)
scene = np.fromfile(HERE / "scene33.f32", "<f4").reshape(N, N, N, 3).astype(np.float64)
# linear Rec.2020 -> CIE XYZ (D65)
M = np.array([[0.6369580483, 0.1446169036, 0.1688809752], [0.2627002120, 0.6779980715, 0.0593017165], [0, 0.0280726930, 1.0609850577]])
xyz = np.clip(scene @ M.T, 0, None).astype(np.float32)

def look(neg, pr, ev, grid=xyz, lights=(0, 0, 0)):
    t = film_conversion(grid, films[neg], films[pr] if pr else None, mode="full", input_colorspace=None,
                        gamma_func="sRGB", output_gamut="Rec. 709", exp_comp=ev,
                        red_light=lights[0], green_light=lights[1], blue_light=lights[2])
    if t.shape[-1] == 1: t = np.repeat(t, 3, -1)
    return np.clip(np.nan_to_num(t), 0, 1)

def balance(neg, pr, lights=(0, 0, 0)):
    lo, hi = -3.0, 3.0
    grey = xyz[16:17, 16:17, 16:17]
    for _ in range(12):
        m = (lo + hi) / 2
        if (look(neg, pr, m, grey, lights).reshape(3) @ [.2126, .7152, .0722]) < 0.5: lo = m
        else: hi = m
    return m

PHOTO = ["Kodak Portra Endura Paper", "Kodak Endura Premier Paper", "Kodak Supra Endura Paper", "Fuji Crystal Archive Super Type C", "Kodak Vision 2383"]
CINE = ["Kodak Vision 2383", "Kodak Vision Premier 2393", "Fuji Eterna-CP Type 3513DI", "Fuji Eterna-CP 3523XD", "Kodak Portra Endura Paper"]
PERIOD = {"Kodak 5247": "Kodak 5381", "Kodak 5248": "Kodak 5381", "Kodak 5250": "Kodak 5381", "Kodak 5247 II": "Kodak 5383", "Kodak EXR 200T 5293": "Kodak 5384", "Kodak EXR 100T 5248": "Kodak EXR 5386"}
SKIP = re.compile(r"(Dev \d+|Alt|alt\.|High|Low)$")

pairs = []
for name, f in films.items():
    if f.stage != "camera" or SKIP.search(name): continue
    if f.density_measure == "bw":
        pairs += [(name, p) for p in ["Kodak Polymax Fine-Art Paper Grade 0", "Kodak Polymax Fine-Art Paper Grade 2", "Kodak Polymax Fine-Art Paper Grade 4", "Kodak 2302"]]
    elif f.film_type == "positive":
        pairs.append((name, None))
        if name in ("Kodachrome 64", "Fuji Velvia 50", "Fuji Provia 100F", "Kodak Ektachrome 100D") or name in source:
            pairs += [(name, "Ilfochrome Micrographic M"), (name, "Kodak Ektachrome Radiance III Paper")]
    else:
        pairs += [(name, p) for p in ([PERIOD[name]] if name in PERIOD else []) + (CINE if f.medium.lower() == "cine" else PHOTO) + (["Vision 2383 ENR", "Vision 2383 bleach bypass"] if name in classics.SILVER else [])]

slug = lambda s: re.sub(r"[^a-z0-9]+", "-", s.lower()).strip("-")
short = lambda s: re.sub(r"^Kodak (Professional )?(?=Portra Endura|Endura|Supra|Polymax|Vision|Ektachrome Radiance)|( Fine-Art)? Paper|Fine-Art ", "", s).replace("Crystal Archive Super Type C", "Crystal Archive").replace("Eterna-CP Type 3513DI", "3513DI").replace("Eterna-CP 3523XD", "3523XD").replace("Ilfochrome Micrographic M", "Ilfochrome").strip()
name_is_technicolor = lambda n: n.startswith("Technicolor")
looks = []
(OUT / "luts").mkdir(parents=True, exist_ok=True)
def save(ident, t):
    q = np.round(t.transpose(2, 1, 0, 3) * 65535).astype(np.int64)            # b, g, r, channel
    d = np.diff(q, axis=2, prepend=0).transpose(3, 0, 1, 2).astype(np.uint16)  # planar, delta along red
    raw = d.astype("<u2").tobytes()
    raw = raw[0::2] + raw[1::2]                                                # low bytes, then high bytes
    (OUT / "luts" / f"{ident}.bin.gz").write_bytes(gzip.compress(raw, 9, mtime=0))

for neg, pr in pairs:
    f = films[neg]; ident = slug(neg + ("-" + short(pr) if pr else ""))
    ev = balance(neg, pr)
    t = look(neg, pr, ev)
    if t.std() < .05 or np.abs(np.diff(t[range(N), range(N), range(N)], axis=0)).max() > .35:
        print("skipped", neg, pr); continue
    save(ident, t)
    kind = "bw" if f.density_measure == "bw" else "cine" if name_is_technicolor(neg) else "slide" if f.film_type == "positive" else "cine" if f.medium.lower() == "cine" else "negative"
    looks.append({"id": ident, "film": neg, "print": short(pr) if pr else None, "maker": (f.manufacturer or "Kodak").replace("Fujifilm", "Fuji"), "kind": kind, "year": f.year, "iso": f.iso, "ev": round(ev, 2)} | ({"source": source[neg]} if neg in source else {}) | ({"era": classics.ERA[neg, pr]} if (neg, pr) in classics.ERA else {}) | ({"note": "Rekonstruktion"} if name_is_technicolor(neg) else {}))
for name, variants in colours.LOOKS.items():
    for variant, (pr, lights, grade) in variants.items():
        ident = slug(f"{name} {variant}".lower().replace("ø", "oe").replace("å", "aa")); ev = balance(colours.NEG, pr, lights)
        t = look(colours.NEG, pr, ev, lights=lights)
        save(ident, colours.teal_orange(t, grade) if grade else t)
        looks.append({"id": ident, "film": name, "print": variant, "maker": "Lysbord", "kind": "colour", "year": None, "iso": None, "ev": round(ev, 2)})
(OUT / "looks.json").write_text(json.dumps(looks, ensure_ascii=False, indent=0))
print(len(looks), "looks", sum(p.stat().st_size for p in (OUT / "luts").iterdir()) / 1e6, "MB")
