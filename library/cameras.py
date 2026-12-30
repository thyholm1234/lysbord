"""Neutral camera profiles (.dcp) from measured spectral sensitivities.

    python library/cameras.py <checkout of rawtoaces-data v1.1.0>

Data: https://github.com/AcademySoftwareFoundation/rawtoaces-data (Apache-2.0), CIE 1931 observer (CIE, CC BY 4.0).
Camera and observer look at the same 190 measured materials under Standard Illuminant A and D65. A white-preserving
matrix takes camera values to XYZ D50 (as LightCraft's tools/spectral_camera_table.py does); a smooth hue/saturation
map then takes up what a matrix cannot. The map's smoothness is chosen on materials left out of the fit, and the 24
ColorChecker patches are never used in it. Profiles are written only for cameras without one in web/profiles.
"""
import json, struct, sys
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path
import colour, numpy as np
from scipy.optimize import minimize
from scipy.sparse import coo_matrix, vstack, diags
from scipy.sparse.linalg import spsolve

ROOT = Path(sys.argv[1]); OUT = Path(__file__).parent.parent / 'web/profiles'
WL = np.arange(380, 781, 5); SHAPE = colour.SpectralShape(380, 780, 5)
D50 = colour.xy_to_XYZ(colour.CCS_ILLUMINANTS['CIE 1931 2 Degree Standard Observer']['D50'])
PRO = colour.RGB_COLOURSPACES['ProPhoto RGB']
TO_PRO, FROM_PRO = PRO.matrix_XYZ_to_RGB, PRO.matrix_RGB_to_XYZ
H, S = 36, 16

# (make, table model): (file/Exif model, shown name, other Exif names). Same sensor and filters by rawtoaces-data's alias list.
CAMERAS = {
 'Canon_Digital_Rebel_XTi': [('Canon EOS 400D DIGITAL', 'Canon EOS 400D', ['Canon EOS DIGITAL REBEL XTi', 'Canon EOS Kiss Digital X'])],
 'Canon_EOS-1D_X_Mark_II': [('Canon EOS-1D X Mark II', None, [])],
 'Canon_EOS-1Ds_Mark_III': [('Canon EOS-1Ds Mark III', None, [])],
 'Canon_EOS_100D': [('Canon EOS 100D', None, ['Canon EOS REBEL SL1', 'Canon EOS Kiss X7'])],
 'Canon_EOS_200D': [('Canon EOS 200D', None, ['Canon EOS Rebel SL2', 'Canon EOS Kiss X9'])],
 'Canon_EOS_5DS': [('Canon EOS 5DS', None, []), ('Canon EOS 5DS R', None, [])],
 'Canon_EOS_5D': [('Canon EOS 5D', None, [])],
 'Canon_EOS_5D_Mark_III': [('Canon EOS 5D Mark III', None, [])],
 'Canon_EOS_600D': [('Canon EOS 600D', None, ['Canon EOS REBEL T3i', 'Canon EOS Kiss X5'])],
 'Canon_EOS_M': [('Canon EOS M', None, [])],
 'Canon_EOS_R10': [('Canon EOS R10', None, []), ('Canon EOS R50', None, [])],
 'Canon_EOS_R5': [('Canon EOS R5 C', None, [])],
 'Canon_EOS_R5m2': [('Canon EOS R5m2', 'Canon EOS R5 Mark II', ['Canon EOS R5 Mark II'])],
 'Canon_EOS_R6m2': [('Canon EOS R6m2', 'Canon EOS R6 Mark II', ['Canon EOS R6 Mark II'])],
 'Canon_EOS_RP': [('Canon EOS 6D Mark II', None, [])],
 'Canon_PowerShot_S90': [('Canon PowerShot S90', None, [])],
 'Fujifilm_GFX_100': [('FUJIFILM GFX 100', 'Fujifilm GFX 100', []), ('FUJIFILM GFX100S', 'Fujifilm GFX 100S', [])],
 'Hasselblad_L1D-20c': [('Hasselblad L1D-20c', 'Hasselblad L1D-20c (DJI Mavic 2 Pro)', [])],
 'Hasselblad_L2D-20c': [('Hasselblad L2D-20c', 'Hasselblad L2D-20c (DJI Mavic 3)', [])],
 'Nikon_D200': [('NIKON D200', 'Nikon D200', [])], 'Nikon_D5100': [('NIKON D5100', 'Nikon D5100', [])],
 'Nikon_D7000': [('NIKON D7000', 'Nikon D7000', [])], 'Nikon_D700': [('NIKON D700', 'Nikon D700', [])],
 'Nikon_D70': [('NIKON D70', 'Nikon D70', [])], 'Nikon_D800E': [('NIKON D800E', 'Nikon D800E', [])],
 'Nikon_D810': [('NIKON D810', 'Nikon D810', [])],
 'Panasonic_DC-GX9': [('Panasonic DC-GX9', 'Panasonic DC-GX9', [])],
 'Sony_DSC-RX100M4': [('SONY DSC-RX100M4', 'Sony DSC-RX100M4', [])],
 'Sony_ILCE-7CM2': [('SONY ILCE-7CM2', 'Sony A7C II (ILCE-7CM2)', [])],
 'Sony_ILCE-7M3': [('SONY ILCE-7M3', 'Sony A7 III (ILCE-7M3)', [])],
 'Sony_ILCE-7RM2': [('SONY ILCE-7RM2', 'Sony A7R II (ILCE-7RM2)', [])],
 'Sony_ILCE-7RM3': [('SONY ILCE-7RM3', 'Sony A7R III (ILCE-7RM3)', ['SONY ILCE-7RM3A'])],
 'Sony_ILCE-7RM4': [('SONY ILCE-7RM5', 'Sony A7R V (ILCE-7RM5)', []), ('SONY ILCE-7RM4A', 'Sony A7R IV A (ILCE-7RM4A)', [])],
 'Sony_ILCE-7SM2': [('SONY ILCE-7SM2', 'Sony A7S II (ILCE-7SM2)', [])],
}

def table(p, n):
    d = json.loads(p.read_text())['spectral_data']['data']['main']
    return np.array([[d[str(w)][i] for i in range(n)] for w in WL], float)
CMF = table(ROOT / 'data/cmf/cmf_1931.json', 3)
TRAIN = table(ROOT / 'data/training/training_spectral.json', 190)
def chart():
    c = colour.SDS_COLOURCHECKERS['ISO 17321-1']
    return np.array([sd.copy().align(SHAPE).values for sd in c.values()]).T
CHART = chart()

def seen(refl, ssf, light, white=D50):
    """(white-balanced camera RGB, XYZ adapted to `white`)"""
    cam = (ssf.T @ (light[:, None] * refl)) / (ssf.T @ light)[:, None]
    k = 1 / (CMF[:, 1] @ light); cat = colour.adaptation.matrix_chromatic_adaptation_VonKries(k * CMF.T @ light, white, transform='Bradford')
    return cam, cat @ (k * CMF.T @ (light[:, None] * refl))
def lab(xyz, white=D50): return colour.XYZ_to_Lab(xyz.T, colour.XYZ_to_xy(white))
def matrix(cam, xyz, white):
    want = lab(xyz, white); build = lambda p: np.stack([p[:3], p[3:], white - p[:3] - p[3:]], 1)
    f = lambda p: float(np.mean(np.linalg.norm(lab(build(p) @ cam, white) - want, axis=1)))
    m = xyz @ np.linalg.pinv(cam)
    return build(minimize(f, np.r_[m[:, 0], m[:, 1]], method='Nelder-Mead', options=dict(maxiter=20000, xatol=1e-8, fatol=1e-8)).x)

def hsv(rgb):
    rgb = np.maximum(rgb, 0); v = rgb.max(0); d = v - rgb.min(0); r, g, b = rgb; e = np.where(d == 0, 1, d)
    h = np.where(v == r, ((g - b) / e) % 6, np.where(v == g, (b - r) / e + 2, (r - g) / e + 4)) * 60
    return np.where(d == 0, 0, h), d / np.where(v == 0, 1, v), v
def rgb(h, s, v):
    k = lambda n: (n + h / 60) % 6
    return np.array([v - v * s * np.clip(np.minimum(k(n), 4 - k(n)), 0, 1) for n in (5, 3, 1)])
def nodes(h, s):
    x = h / 360 * H; y = np.clip(s, 0, 1) * (S - 1); i = np.floor(x).astype(int); j = np.minimum(np.floor(y).astype(int), S - 2); a, b = x - i, y - j
    return [((i + p) % H * S + j + q, (a if p else 1 - a) * (b if q else 1 - b)) for p in (0, 1) for q in (0, 1)]
def smooth():
    r, c, v = [], [], []; n = 0
    def row(ix, w):
        nonlocal n; r.extend([n] * len(ix)); c.extend(ix); v.extend(w); n += 1
    for i in range(H):
        for j in range(S):
            row([(i - 1) % H * S + j, i * S + j, (i + 1) % H * S + j], np.array([1, -2, 1]) * (.3 + j / S))
            if 0 < j < S - 1: row([i * S + j - 1, i * S + j, i * S + j + 1], [1, -2, 1])
    a = coo_matrix((v, (r, c)), (n, H * S)); keep = diags(np.full(H * S, .03)).tocoo()        # far from any material: no change
    zero = coo_matrix((np.full(H, 30.), (np.arange(H), np.arange(H) * S)), (H, H * S))        # greys stay grey
    return vstack([a, keep, zero]).tocsr()
SMOOTH = smooth()
def fit_map(cam, xyz, m, lam):
    h, s, v = hsv(TO_PRO @ m @ cam); h2, s2, v2 = hsv(TO_PRO @ xyz); k = len(h)
    a = coo_matrix((np.concatenate([w for _, w in nodes(h, s)]), (np.tile(np.arange(k), 4), np.concatenate([i for i, _ in nodes(h, s)]))), (k, H * S)).tocsr()
    want = [((h2 - h + 180) % 360 - 180) / 60, np.log(np.maximum(s2, 1e-3) / np.maximum(s, 1e-3)), np.log(v2 / v)]
    out = []
    for q, t in enumerate(want):
        w = np.minimum(s, s2) if q < 2 else np.maximum(np.minimum(s, s2), .02) ; t = np.clip(t, -.5, .5)
        out.append(spsolve((a.T @ diags(w ** 2) @ a + lam * (SMOOTH.T @ SMOOTH)).tocsc(), a.T @ (w ** 2 * t)))
    return np.stack([out[0] * 60, np.exp(out[1]), np.exp(out[2])], 1).reshape(H, S, 3)
def apply_map(t, cam, m):
    p = TO_PRO @ m @ cam; h, s, v = hsv(p); f = t.reshape(-1, 3); d = sum(f[i] * w[:, None] for i, w in nodes(h, s))
    return FROM_PRO @ rgb((h + d[:, 0]) % 360, np.clip(s * d[:, 1], 0, 1), v * d[:, 2])
def de(a, b): return colour.delta_E(lab(a), lab(b), method='CIE 2000')

def dcp(name, tags):
    """A DCP is a TIFF with the magic RC and one directory of profile tags."""
    fmt = {2: (1, None), 3: (2, 'H'), 4: (4, 'I'), 10: (8, None), 11: (4, 'f')}; entries, blob = [], b''; start = 8 + 2 + 12 * len(tags) + 4
    for tag, kind, val in sorted(tags):
        if kind == 2: raw = val.encode() + b'\0'; count = len(raw)
        elif kind == 10: raw = b''.join(struct.pack('<ii', round(x * 1e6), 1000000) for x in np.ravel(val)); count = np.size(val)
        else: val = np.ravel(val); raw = struct.pack(f'<{len(val)}{fmt[kind][1]}', *val); count = len(val)
        if len(raw) <= 4: entries.append(struct.pack('<HHI', tag, kind, count) + raw.ljust(4, b'\0'))
        else: entries.append(struct.pack('<HHII', tag, kind, count, start + len(blob))); blob += raw.ljust(len(raw) + 3 & ~3, b'\0')
    return b'IIRC' + struct.pack('<IH', 8, len(tags)) + b''.join(entries) + b'\0\0\0\0' + blob

def solve(ssf):
    res, tags = {}, []
    for n, (light, code) in enumerate((('A', 17), ('D65', 21))):
        L = colour.SDS_ILLUMINANTS[light].copy().align(SHAPE).values
        cam, xyz = seen(TRAIN, ssf, L); m = matrix(cam, xyz, D50)
        folds = np.random.default_rng(1).permutation(190) % 5; best = None
        ms = [matrix(cam[:, folds != f], xyz[:, folds != f], D50) for f in range(5)]
        base = np.empty(190)
        for f in range(5): base[folds == f] = de(ms[f] @ cam[:, folds == f], xyz[:, folds == f])
        for lam in (.03, .1, .3, 1, 3):
            e = np.empty(190)
            for f in range(5): e[folds == f] = de(apply_map(fit_map(cam[:, folds != f], xyz[:, folds != f], ms[f], lam), cam[:, folds == f], ms[f]), xyz[:, folds == f])
            if best is None or e.mean() < best[0].mean(): best = e, lam
        t = fit_map(cam, xyz, m, best[1]); cc, cx = seen(CHART, ssf, L)
        a, b = de(m @ cc, cx), de(apply_map(t, cc, m), cx)
        res[light] = dict(left_out=[base.mean(), best[0].mean()], chart=[a.mean(), b.mean()], chart_max=[a.max(), b.max()], lam=best[1], shift=[abs(t[..., 0]).max(), t[..., 1].min(), t[..., 1].max(), t[..., 2].min(), t[..., 2].max()])
        k = 1 / (CMF[:, 1] @ L); white = k * CMF.T @ L; c0, x0 = seen(TRAIN, ssf, L, white)
        x2c = np.diag(ssf.T @ L) @ np.linalg.inv(matrix(c0, x0, white)); x2c /= (x2c @ white).max()
        tags += [(50721 + n, 10, x2c), (50964 + n, 10, m), (50778 + n, 3, [code]), (50938 + n, 11, t)]
    return res, tags

def main():
    index = json.loads((OUT / 'index.json').read_text()); index = [c for c in index if not c['licence'].startswith('Apache')]; [f.unlink() for f in OUT.glob('* Lysbord.dcp') if f.name not in {c['file'] for c in index}]; report = {}
    with ProcessPoolExecutor() as pool: solved = list(pool.map(solve, [table(ROOT / f'data/camera/{s}_380_780_5.json', 3) for s in CAMERAS]))
    for (src, models), (res, tags) in zip(CAMERAS.items(), solved):
        report[src] = res
        print(f"{src:26}", *(f"{l}: udeladt {r['left_out'][0]:.2f}->{r['left_out'][1]:.2f} kort {r['chart'][0]:.2f}->{r['chart'][1]:.2f} maks {r['chart_max'][0]:.1f}->{r['chart_max'][1]:.1f} lam {r['lam']} {np.round(r['shift'],2).tolist()}" for l, r in res.items()), flush=True)
        for model, name, also in models:
            name = name or model; label = f'{model} Lysbord neutral'
            (OUT / f'{model}.dcp').write_bytes(dcp(model, tags + [(50708, 2, model), (50936, 2, label), (50937, 4, [H, S, 1]), (50941, 4, [0]), (50942, 2, 'Lysbord 2026. Made from rawtoaces-data (Apache-2.0)')]))
            slug = ''.join(ch if ch.isalnum() else '-' for ch in f'{model}-{model}'.lower())
            index.append(dict(model=model, name=name, file=f'{model}.dcp', profile=f'dcp:{slug}', licence='Apache-2.0', **({'also': also} if also else {})))
    index.sort(key=lambda c: c['name'].lower())
    (OUT / 'index.json').write_text(json.dumps(index, ensure_ascii=False, indent=0) + '\n'); print(len(index), 'kameraer')
    return report
if __name__ == '__main__': main(); import soft_curve; soft_curve.main()
