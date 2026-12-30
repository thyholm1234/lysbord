"""Coloured cinema looks: one film and print, timed towards a colour.

Green, blue, red and brown are made as a laboratory does it: the printer's red, green and blue lights are moved off neutral
(brown also keeps silver in the print). Teal and orange can't be printed that way, it is a digital grade: on top of the film,
shadows go teal, light tones go warm, and other hues are drawn towards those two.
"""
import colour
import numpy as np

NEG, PRINT, BYPASS = "Kodak Vision3 500T 5219", "Kodak Vision 2383", "Vision 2383 bleach bypass"
# name: {variant: (print, (red, green, blue) light, teal/orange strength)}
LOOKS = {
    "Grøn": {"Let": (PRINT, (0, -.25, .08), 0), "Kraftig": (PRINT, (.05, -.55, .2), 0), "Bleach bypass": (BYPASS, (.05, -.45, .1), 0)},
    "Blå": {"Let": (PRINT, (.2, .02, -.2), 0), "Kraftig": (PRINT, (.5, .08, -.4), 0), "Bleach bypass": (BYPASS, (.4, .05, -.3), 0)},
    "Rød": {"Let": (PRINT, (-.22, .1, .08), 0), "Kraftig": (PRINT, (-.5, .22, .16), 0), "Bleach bypass": (BYPASS, (-.4, .2, .15), 0)},
    "Brun": {"Let": (PRINT, (-.15, 0, .25), 0), "Kraftig": (PRINT, (-.32, 0, .5), 0), "Bleach bypass": (BYPASS, (-.32, 0, .5), 0)},
    "Teal og orange": {"Let": (PRINT, (0, 0, 0), .5), "Kraftig": (PRINT, (0, 0, 0), 1), "Bleach bypass": (BYPASS, (0, 0, 0), 1)},
}

def teal_orange(t, k):
    lab = colour.XYZ_to_Oklab(colour.RGB_to_XYZ(t, "sRGB", apply_cctf_decoding=True))
    L, a, b = np.moveaxis(lab, -1, 0); c, h = np.hypot(a, b), np.arctan2(b, a)
    warm, cool = np.radians(55), np.radians(215)
    d = lambda x: (h - x + np.pi) % (2 * np.pi) - np.pi
    # hues slide towards the nearer of the two, smoothly on both sides so nothing tears
    w = 1 / (1 + np.exp(-6 * (np.cos(d(warm)) - np.cos(d(cool))) / 2))
    ta, tb = w * np.cos(warm) + (1 - w) * np.cos(cool), w * np.sin(warm) + (1 - w) * np.sin(cool)
    m = .55 * k; a, b = (1 - m) * a + m * c * ta, (1 - m) * b + m * c * tb
    s = np.clip((L - .08) / .75, 0, 1); s = s * s * (3 - 2 * s)                       # 0 in the shadows, 1 in the light
    edge = np.clip(L / .2, 0, 1) * np.clip((1.02 - L) / .25, 0, 1)                    # black and white stay clean
    a = a + k * edge * .035 * ((1 - s) * np.cos(cool) + .8 * s * np.cos(warm)); b = b + k * edge * .035 * ((1 - s) * np.sin(cool) + .8 * s * np.sin(warm))
    return np.clip(colour.XYZ_to_RGB(colour.Oklab_to_XYZ(np.stack([L, a, b], -1)), "sRGB", apply_cctf_encoding=True), 0, 1)
