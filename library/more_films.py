"""Film data from three other open projects, turned into Spectral Film LUT's own format.

Both are read from datasheets and licensed CC BY-SA 4.0, so every look made from them is CC BY-SA 4.0 too:
  Fotufilm     https://github.com/DhaliwalX/fotufilm-engine   (c) 2026 MUAStudio Inc.
  spektrafilm  https://github.com/andreavolpato/spektrafilm   (c) 2026 Andrea Volpato
  Negs         https://github.com/noahhaasis/negs             (c) 2026 Noah Haasis, made with spektrafilm's method and generic dyes

Left out on purpose: films that Spectral Film LUT already has, and profiles that aren't measured film data
(LomoChrome, Infrared Color, Color Negative 100), that are the same as another film (Kodacolor 100 = Gold 200),
or whose dyes can't be read as three colour layers (Phoenix 200, instax).
"""
import json
from pathlib import Path
import numpy as np
from spectral_film_lut.core.densiometry import DENSIOMETRY
from spectral_film_lut.data.film_data import FilmData

FOTUFILM = {  # file: (name, maker, year, iso, medium). Years only where they are well known.
    "kodachrome25": ("Kodachrome 25", "Kodak", 1974, 25, "photo"), "kodachrome200": ("Kodachrome 200", "Kodak", 1986, 200, "photo"),
    "agfachrome50": ("Agfachrome RSX II 50", "Agfa", None, 50, "photo"), "agfachrome100": ("Agfachrome RSX II 100", "Agfa", None, 100, "photo"),
    "agfachrome200": ("Agfachrome RSX II 200", "Agfa", None, 200, "photo"), "astia100f": ("Fuji Astia 100F", "Fuji", 2003, 100, "photo"),
    "superia200": ("Fuji Superia 200", "Fuji", None, 200, "photo"), "pro160ns": ("Fuji Pro 160NS", "Fuji", None, 160, "photo"),
    "fuji200": ("Fuji 200", "Fuji", None, 200, "photo"), "fuji400": ("Fuji 400", "Fuji", None, 400, "photo"),
    "cinestill400d": ("CineStill 400D", "CineStill", 2022, 400, "photo"), "cinestill800t": ("CineStill 800T", "CineStill", 2012, 800, "photo"),
    "f64d": ("Fuji F-64D", "Fuji", None, 64, "cine"), "reala500d": ("Fuji Reala 500D", "Fuji", None, 500, "cine"),
    "acros100": ("Fuji Acros 100 II", "Fuji", 2019, 100, "photo"), "delta3200": ("Ilford Delta 3200", "Ilford", 1998, 3200, "photo"),
    "fp4plus125": ("Ilford FP4 Plus 125", "Ilford", 1990, 125, "photo"), "hp5plus400": ("Ilford HP5 Plus 400", "Ilford", 1989, 400, "photo"),
    "tmax100": ("Kodak T-Max 100", "Kodak", 1986, 100, "photo"),
}
SPEKTRAFILM = {"fujifilm_velvia_100": ("Fuji Velvia 100", "Fuji", None, 100, "photo")}
NEGS = {
    "fujifilm_velvia_100f": ("Fuji Velvia 100F", "Fuji", None, 100, "photo"), "fujifilm_provia_400f": ("Fuji Provia 400F", "Fuji", None, 400, "photo"),
    "fujifilm_provia_400x": ("Fuji Provia 400X", "Fuji", 2006, 400, "photo"), "fujifilm_64t_type_ii": ("Fuji 64T Type II", "Fuji", None, 64, "photo"),
    "fujifilm_sensia_100": ("Fuji Sensia 100", "Fuji", None, 100, "photo"), "fujifilm_sensia_200": ("Fuji Sensia 200", "Fuji", None, 200, "photo"),
    "fujifilm_sensia_400": ("Fuji Sensia 400", "Fuji", None, 400, "photo"), "fujifilm_pro_800z": ("Fuji Pro 800Z", "Fuji", None, 800, "photo"),
    "fujifilm_superia_1600": ("Fuji Superia 1600", "Fuji", None, 1600, "photo"), "fujifilm_true_definition_400": ("Fuji True Definition 400", "Fuji", None, 400, "photo"),
    "fujifilm_reala_ace": ("Fujifilm Reala Ace 100", "Fuji", 2024, 100, "photo"), "kodak_portra_400nc": ("Kodak Portra 400NC", "Kodak", None, 400, "photo"),
    "kodak_portra_400vc": ("Kodak Portra 400VC", "Kodak", None, 400, "photo"), "agfa_portrait_xps_160": ("Agfa Portrait XPS 160", "Agfa", None, 160, "photo"),
    "konica_professional_160": ("Konica Professional 160", "Konica", None, 160, "photo"), "fujifilm_eterna_250": ("Fuji Eterna 250T", "Fuji", None, 250, "cine"),
    "fujifilm_eterna_250d": ("Fuji Eterna 250D", "Fuji", None, 250, "cine"), "fujifilm_eterna_400": ("Fuji Eterna 400T", "Fuji", None, 400, "cine"),
    "fujifilm_eterna_vivid_160": ("Fuji Eterna Vivid 160T", "Fuji", None, 160, "cine"), "fujifilm_eterna_vivid_250d": ("Fuji Eterna Vivid 250D", "Fuji", None, 250, "cine"),
}
WL = np.arange(380, 781, 5)
soft = lambda x: np.logaddexp(0, x)

def curve(c, reversal, h):
    """Density against log exposure in lux seconds. 0 on the source's axis is middle grey."""
    x = np.arange(-3.5, 3.01, .05)
    if "sampled" in c:
        sx, sy = np.array(c["sampled"]["logExposure"]), np.array(c["sampled"]["density"])
        rising = np.flatnonzero(np.abs(np.diff(sy)) > 1e-4)
        x = np.arange(max(-3.5, sx[rising[0]] - .3), min(3, sx[rising[-1] + 1]) + .01, .05); y = np.interp(x, sx, sy); top = sy.max() + sy.min()
    else:
        part = lambda p, x: p["gamma"] * np.clip(p["toeWidth"] * soft((x - p["toe"]) / p["toeWidth"]) - p["shoulderWidth"] * soft((x - p["shoulder"]) / p["shoulderWidth"]), 0, p["shoulder"] - p["toe"])
        f = lambda x: c["dMin"] + part(c, x) + (part(c["secondary"], x) if c.get("secondary") else 0)
        y = f(x); top = f(np.array(-20.)) + f(np.array(20.))
    if reversal: y = top - y
    return {float(a + h): float(b) for a, b in zip(x, y)}

def spectrum(v, log=False):
    v = np.array([np.nan if a is None else a for a in v], float); ok = np.isfinite(v)
    if log: ok &= v > v[ok].max() * 1e-4; v = np.log10(np.where(ok, v, 1))
    return {float(a): float(b) for a, b in zip(WL[ok], v[ok])}

def fotufilm(root):
    for stock, (name, maker, year, iso, medium) in FOTUFILM.items():
        j = json.loads((Path(root) / f"Sources/FotufilmCore/Stocks/{stock}.json").read_text()); s = j["spectral"]
        mono, rev = j["isMonochrome"], j["isReversal"]; n = 1 if mono else 3; h = float(np.log10(12.5 / iso))
        yield "Fotufilm", FilmData(name=name, manufacturer=maker, year=year, iso=iso, medium=medium, stage="camera", film_type="positive" if rev else "negative",
            density_measure="bw" if mono else "status_a" if rev else "status_m", exposure_kelvin=int(j.get("referenceIlluminantKelvin", 5500)), d_min_adjustment=False,
            sensiometric_curve=[curve(c, rev, h) for c in j["curves"][:n]], log_sensitivity=[spectrum(v, True) for v in s["layerSensitivity"][:n]],
            spectral_density=None if mono else [spectrum(v) for v in s["imageDyeDensity"]], d_min_sd=spectrum(s["minimumDensity"]) if "minimumDensity" in s else None)

def spektra_profile(path, name, maker, year, iso, medium):
    """One film in spektrafilm's profile format, which Negs uses too."""
    j = json.loads(Path(path).read_text()); d = j["data"]; rev = j["info"]["type"] == "positive"
    num = lambda k: np.array(d[k], float)  # null -> nan
    dye, base = num("channel_density"), np.nan_to_num(num("base_density")); status = "status_a" if rev else "status_m"
    # these curves count dye in each layer: what a densitometer reads is all three dyes and the base
    grid = np.arange(380, 781, 10); at = lambda v: np.interp(grid, WL[np.isfinite(v)], v[np.isfinite(v)])  # ends held where the sheet stops
    read = DENSIOMETRY[status].T; dens = num("density_curves") @ (read @ np.stack([at(v) for v in dye.T], 1)).T + read @ at(base)
    x = num("log_exposure") + np.log10(12.5 / iso)
    return FilmData(name=name, manufacturer=maker, year=year, iso=iso, medium=medium, stage="camera", film_type="positive" if rev else "negative", density_measure=status, d_min_adjustment=False,
        sensiometric_curve=[dict(zip(x.tolist(), v.tolist())) for v in dens.T], log_sensitivity=[{float(w): float(v) for w, v in zip(WL, c) if np.isfinite(v)} for c in num("log_sensitivity").T],
        spectral_density=[{float(w): float(v) for w, v in zip(grid, at(c))} for c in dye.T], d_min_sd=spectrum(base))

def spektrafilm(root):
    for stock, about in SPEKTRAFILM.items(): yield "spektrafilm", spektra_profile(Path(root) / f"src/spektrafilm/data/profiles/{stock}.json", *about)

def negs(root):
    for stock, about in NEGS.items(): yield "Negs", spektra_profile(Path(root) / f"data/profiles/{stock}.json", *about)
