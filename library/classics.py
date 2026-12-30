"""Classic cinema processes that Spectral Film LUT doesn't offer ready-made.

Technicolor Process 4: Spectral Film LUT holds the dyes and the matrix film's curve, but its author left the process
unfinished. The rest follows his notes: three black-and-white separations through colour filters (Eastman 5222's
sensitivity and curve), each printed on matrix film, each matrix carrying one dye. A reconstruction, not a measurement.

Silver left in the print ("bleach bypass" and ENR): the print keeps the silver that is developed together with the dye.
American Cinematographer, November 1998, gives the infrared density of the retained silver: about 2.4 with all of it left,
about 0.6 in the milder processes. Read here as the density in full black. Silver is grey, so it dulls colours and deepens shadows.
"""
import copy
from dataclasses import replace
import numpy as np
from spectral_film_lut.core.wratten_filters import WRATTEN
from spectral_film_lut.data.reversal_film.technicolor_iv import TECHNICOLOR_IV
from spectral_film_lut.film_spectral import FilmSpectral

GRID = np.arange(380, 781, 10)
def held(d): x = sorted(d); return {float(w): float(v) for w, v in zip(GRID, np.interp(GRID, x, [d[k] for k in x]))}

def separation(pan, *names):
    s = pan.sensitivity[:, 0].astype(float)
    for n in names: s = s * np.asarray(WRATTEN[n], float).reshape(-1)[:len(s)]
    ok = s > s.max() * 1e-4
    return {float(w): float(np.log10(v)) for w, v, k in zip(GRID, s, ok) if k}

# The matrix curve alone gives a print much softer than any cinema print. Eastman's own prints ask for about 1.6, and
# Technicolor is known for being harder than those. 2.0 was chosen by eye.
CONTRAST = 2.0
def matrix():
    """The matrix film's curve, steepened around grey."""
    m = TECHNICOLOR_IV.sensiometric_curve[0]; x = np.array(sorted(m)); y = np.array([m[k] for k in x])
    grey = np.interp(1.0, y, x); return grey + (x - grey) / CONTRAST, y

def technicolor_iv(pan):
    mx, my = matrix()
    x, neg = np.asarray(pan.log_exposure, float), np.asarray(pan.density_curve[0], float)
    grey = np.interp(1.0, my, mx)                                   # the matrix exposure that gives a grey of density 1
    d = np.interp(grey - (neg - float(pan.d_ref[0])), mx, my)[::8]
    curve = {float(a): float(b) for a, b in zip(x[::8], d)}
    return FilmSpectral(replace(TECHNICOLOR_IV, name="Technicolor Process 4", medium="cine", iso=None, lad=[1.0] * 3, d_min_adjustment=False,
        log_sensitivity=[separation(pan, "25"), separation(pan, "58"), separation(pan, "47")], sensiometric_curve=[curve] * 3,
        spectral_density=[held(d) for d in TECHNICOLOR_IV.spectral_density]), gray_value=None)

def with_silver(film, name, black):
    """The same print with silver left in it, `black` density of it in full black."""
    f = copy.copy(film); f.name = name; dyes = film.get_spectral_density
    share = black / float(sum(np.max(c) for c in film.density_curve))
    f.get_spectral_density = lambda *a, **k: dyes(*a, **k) + share
    return f

def add(films):
    pan = films["Kodak 5222"]
    films["Technicolor Process 4"] = technicolor_iv(pan)
    films["Vision 2383 bleach bypass"] = with_silver(films["Kodak Vision 2383"], "Vision 2383 bleach bypass", 2.4)
    films["Vision 2383 ENR"] = with_silver(films["Kodak Vision 2383"], "Vision 2383 ENR", 0.6)

SILVER = ["Kodak Vision 320T 5277", "Kodak EXR 100T 5248", "Kodak Vision3 500T 5219", "Kodak Vision3 250D 5207"]
# (film, print): the decade the pair belongs to
ERA = {("Technicolor Process 4", None): "1930-50'erne", ("Kodak 5247", "Kodak 5381"): "1950'erne", ("Kodak 5248", "Kodak 5381"): "1950'erne", ("Kodak 5250", "Kodak 5381"): "1960'erne",
    ("Kodak 5222", "Kodak 2302"): "1960'erne", ("Kodak 5247 II", "Kodak 5383"): "1970'erne", ("Kodak EXR 200T 5293", "Kodak 5384"): "1980'erne", ("Kodak EXR 100T 5248", "Kodak EXR 5386"): "1990'erne",
    ("Kodak Vision 320T 5277", "Kodak Vision 2383"): "1990'erne", ("Kodak Vision 320T 5277", "Vision 2383 ENR"): "1990'erne", ("Kodak Vision 320T 5277", "Vision 2383 bleach bypass"): "1990'erne",
    ("Fuji Eterna 500", "Fuji Eterna-CP Type 3513DI"): "2000'erne", ("Kodak Vision3 500T 5219", "Kodak Vision 2383"): "2000'erne", ("Kodak Vision3 500T 5219", "Vision 2383 bleach bypass"): "2000'erne"}
