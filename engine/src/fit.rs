use crate::color::{de2000, lab, lab_lin};
use crate::cube::Cube;
use crate::model::*;
use lightcraft_color::perceptual::{lab_to_lch, oklab_from_2020};

pub struct Sample {
    pub rgb: [f32; 3],
    pub work: [f32; 3],
    pub target: [f32; 3],
    pub w: f32,
    /// rows of the residual: ΔL, ΔC, ΔH over their CIEDE-like tolerances
    m: [[f32; 3]; 3],
}

fn sample(rgb: [f32; 3], w: f32, cube: &Cube) -> Sample {
    let t = cube.apply(rgb);
    let target = lab(t);
    let c = target[1].hypot(target[2]);
    let sl = 1.0 + 0.015 * (target[0] - 50.0).powi(2) / (20.0 + (target[0] - 50.0).powi(2)).sqrt();
    let (sc, sh) = (1.0 + 0.045 * c, 1.0 + 0.012 * c);
    let (ca, sa) = if c > 1e-3 { (target[1] / c, target[2] / c) } else { (1.0, 0.0) };
    // (CIEDE2000 stretches a* near neutral)
    let g = 1.0 + 0.5 * (1.0 - (c.powi(7) / (c.powi(7) + 6.1035156e9)).sqrt());
    Sample { rgb, work: to_working(rgb), target, w, m: [[1.0 / sl, 0.0, 0.0], [0.0, ca * g / sc, sa / sc], [0.0, -sa * g / sh, ca / sh]] }
}

/// How common a colour is in photographs, roughly: most are muted.
pub fn commonness(rgb: [f32; 3]) -> f32 {
    let l = lab(rgb);
    (-(l[1].hypot(l[2]) / 32.0).powf(1.3)).exp()
}

/// The roll-offs: greys and soft tints near white and black, where a small error in L shows in how the picture ends.
pub fn ends(cube: &Cube, w: f32) -> Vec<Sample> {
    const TINTS: [[f32; 3]; 4] = [[1.0, 0.92, 0.84], [0.84, 0.93, 1.0], [1.0, 0.88, 0.92], [0.9, 1.0, 0.9]];
    let mut v = Vec::new();
    for i in 0..=24 {
        let k = i as f32 / 24.0;
        for g in [0.12 * k, 0.64 + 0.36 * k] {
            v.push(sample([g; 3], w, cube));
            v.extend(TINTS.map(|t| sample(t.map(|x| x * g), w / 5.0, cube)));
        }
    }
    v
}

pub fn training(cube: &Cube, n: usize) -> Vec<Sample> {
    let mut v = Vec::new();
    for i in 0..=48 {
        let g = i as f32 / 48.0;
        v.push(sample([g; 3], 3.0, cube));
    }
    for (li, sat) in [1.0f32, 0.62, 0.36, 0.16].into_iter().enumerate() {
        let off = li as f32 * 0.25 / (n - 1) as f32;
        for b in 0..n { for g in 0..n { for r in 0..n {
            if r == g && g == b { continue; }
            let c = [r, g, b].map(|k| (k as f32 / (n - 1) as f32 + if k + 1 < n { off } else { 0.0 }).min(1.0));
            let y = (c[0] + c[1] + c[2]) / 3.0;
            let c = c.map(|x| y + (x - y) * sat);
            v.push(sample(c, 0.04 + 0.96 * commonness(c), cube));
        }}}
    }
    // the deep shadows: a coarse grid over the whole cube barely visits them, night skies and dark clothes do
    const D: [f32; 6] = [0.0, 0.05, 0.1, 0.16, 0.24, 0.33];
    for b in D { for g in D { for r in D {
        if r == g && g == b { continue; }
        let c = [r, g, b];
        v.push(sample(c, 0.04 + 0.8 * commonness(c), cube));
    }}}
    v
}

/// Held-out colours: (natural = weighted like photos) pseudo-random, never used in the fit.
pub fn holdout(cube: &Cube, n: usize, natural: bool) -> Vec<Sample> {
    let mut s = 0x9E3779B97F4A7C15u64;
    let mut rnd = || { s ^= s << 13; s ^= s >> 7; s ^= s << 17; (s >> 40) as f32 / 16777216.0 };
    let mut v = Vec::new();
    while v.len() < n {
        let c = [rnd(), rnd(), rnd()];
        let k = rnd();
        if !natural || k < commonness(c) { v.push(sample(c, 1.0, cube)); }
    }
    v
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Score { pub mean: f32, pub p95: f32, pub p99: f32, pub max: f32, pub within1: f32, pub within2: f32, pub within3: f32 }
pub fn score(st: &Stages, s: &[Sample]) -> Score {
    let mut d: Vec<f32> = s.iter().map(|x| de2000(lab_lin(st.all(x.work)), x.target)).collect();
    of(&mut d)
}
pub fn of(d: &mut [f32]) -> Score {
    d.sort_by(f32::total_cmp);
    let n = d.len().max(1) as f32;
    let q = |p: f32| d.get(((n - 1.0) * p) as usize).copied().unwrap_or(0.0);
    let within = |t: f32| 100.0 * d.iter().filter(|x| **x <= t).count() as f32 / n;
    Score { mean: d.iter().sum::<f32>() / n, p95: q(0.95), p99: q(0.99), max: q(1.0), within1: within(1.0), within2: within(2.0), within3: within(3.0) }
}

struct Trace { a: Vec<[f32; 3]>, f: Vec<[f32; 3]>, b: Vec<[f32; 3]>, c: Vec<[f32; 3]> }

pub struct Fitter<'a> {
    pub s: Vec<Sample>,
    pub p: Params,
    pub iter: usize,
    pub cost: f64,
    lambda: f64,
    prior: f64,
    robust: Vec<f32>,
    pub progress: &'a mut dyn FnMut(f32),
    pub total: usize,
    pub patience: usize,
    pub jpeg: bool,
}

impl Fitter<'_> {
    fn resid(&self, k: usize, lin: [f32; 3]) -> [f32; 3] {
        let s = &self.s[k];
        let l = lab_lin(lin);
        let d = [l[0] - s.target[0], l[1] - s.target[1], l[2] - s.target[2]];
        let w = (s.w * self.robust[k]).sqrt();
        std::array::from_fn(|i| w * (s.m[i][0] * d[0] + s.m[i][1] * d[1] + s.m[i][2] * d[2]))
    }
    /// Smoothness and size prior, small: keeps unused controls near neutral and curves free of kinks.
    fn penalty(&self, v: &[f64]) -> f64 {
        let n = Params::neutral(false).v;
        let q = self.prior * self.s.len() as f64;
        v.iter().enumerate().map(|(i, x)| if pinned(i) { 0.0 } else { let z = n.get(i).copied().unwrap_or(if (i.wrapping_sub(PTS)) % PP >= 4 { 50.0 } else { 0.0 }); q * ((x - z) / scale(i)).powi(2) }).sum()
    }
    fn trace(&self, p: &Params) -> (Stages, Trace, Vec<f32>, f64) {
        let st = Stages::new(&p.settings());
        let a: Vec<_> = self.s.iter().map(|s| st.s0(s.work)).collect();
        let f: Vec<_> = a.iter().map(|d| st.f1(*d)).collect();
        let b: Vec<_> = f.iter().map(|d| Stages::lch(*d)).collect();
        let c: Vec<_> = b.iter().map(|d| st.f2(*d)).collect();
        let r: Vec<f32> = c.iter().enumerate().flat_map(|(k, d)| self.resid(k, st.f3(*d))).collect();
        let cost = r.iter().map(|x| f64::from(*x).powi(2)).sum::<f64>() + self.penalty(&p.v);
        (st, Trace { a, f, b, c }, r, cost)
    }
    pub fn run(&mut self, iters: usize) {
        let ns = self.s.len();
        let (mut st, mut tr, mut r, mut cost) = self.trace(&self.p);
        let mut stall = 0;
        for _ in 0..iters {
            self.iter += 1;
            (self.progress)(self.iter as f32 / self.total as f32);
            let np = self.p.v.len();
            let active: Vec<usize> = (0..np).filter(|&i| !(self.p.bw && (COL..GRD).contains(&i)) && !(!self.jpeg && (EXT..EXT + 6).contains(&i))).collect();
            let mut jac: Vec<Vec<f32>> = Vec::with_capacity(active.len());
            for &i in &active {
                let mut q = self.p.clone();
                let mut h = step(i);
                if q.v[i] + h > bounds(i).1 { h = -h; }
                q.v[i] += h;
                let s2 = st.changed(&q.settings(), i);
                let mut col = Vec::with_capacity(ns * 3);
                for k in 0..ns {
                    // stage by stage, stopping where the change reaches nothing (most sliders act on a few colours)
                    let lch = if i < COL || i == EXT + 6 {
                        let a = if i < MIX || i == EXT + 6 { tr.a[k] } else { s2.s0(self.s[k].work) };
                        if a == tr.a[k] && (MIX..COL).contains(&i) { None } else {
                            let f = s2.f1(a);
                            (f != tr.f[k]).then(|| Stages::lch(f))
                        }
                    } else { Some(tr.b[k]) };
                    let d = lch.map(|x| if (GRD..EXT).contains(&i) { tr.c[k] } else { s2.f2(x) });
                    let v = match d {
                        Some(d) if (GRD..EXT).contains(&i) || d != tr.c[k] => self.resid(k, s2.f3(d)),
                        _ => { col.extend([0.0; 3]); continue; }
                    };
                    // parameters in units of their scale
                    let g = (scale(i) / h) as f32;
                    for o in 0..3 { col.push((v[o] - r[k * 3 + o]) * g); }
                }
                jac.push(col);
            }
            let n = active.len();
            let neutral = Params::neutral(false).v;
            let q = self.prior * ns as f64;
            let mut h = vec![0.0f64; n * n];
            let mut g = vec![0.0f64; n];
            for i in 0..n {
                for j in 0..=i {
                    let d = dot(&jac[i], &jac[j]);
                    h[i * n + j] = d;
                    h[j * n + i] = d;
                }
                let ai = active[i];
                g[i] = dot(&jac[i], &r);
                if !pinned(ai) {
                    let z = neutral.get(ai).copied().unwrap_or(if (ai.wrapping_sub(PTS)) % PP >= 4 { 50.0 } else { 0.0 });
                    h[i * n + i] += q;
                    g[i] += q * (self.p.v[ai] - z) / scale(ai);
                }
            }
            let mut better = false;
            for _ in 0..7 {
                let mut m = h.clone();
                for i in 0..n { m[i * n + i] += self.lambda * (h[i * n + i] + 1e-3 * ns as f64); }
                if let Some(x) = cholesky(&mut m, &g, n) {
                    let mut t = self.p.clone();
                    for (k, &i) in active.iter().enumerate() {
                        let (lo, hi) = bounds(i);
                        let lim = 1.5 * scale(i);
                        t.v[i] = (t.v[i] - (x[k] * scale(i)).clamp(-lim, lim)).clamp(lo, hi);
                    }
                    monotone(&mut t);
                    let (s3, t3, r3, c3) = self.trace(&t);
                    if c3 < cost {
                        stall = if c3 > cost * 0.998 { stall + 1 } else { 0 };
                        (st, tr, r, cost) = (s3, t3, r3, c3);
                        self.p = t;
                        self.lambda = (self.lambda * 0.3).max(1e-7);
                        better = true;
                        break;
                    }
                }
                self.lambda = (self.lambda * 5.0).min(1e4);
            }
            if !better || stall >= self.patience { break; }
        }
        self.cost = cost;
    }
    fn errors(&self) -> (Vec<[f32; 3]>, Vec<f32>) {
        let st = Stages::new(&self.p.settings());
        let at: Vec<_> = self.s.iter().map(|s| lab_to_lch(oklab_from_2020(st.f1(st.s0(s.work))))).collect();
        let e = self.s.iter().map(|s| de2000(lab_lin(st.fast(s.work)), s.target)).collect();
        (at, e)
    }
    /// A Point Color where the remaining error is largest over a neighbourhood.
    pub fn add_point(&mut self) {
        let (at, e) = self.errors();
        let mut best = (0.0f32, 0usize);
        for i in 0..at.len() {
            if at[i][1] < 0.025 { continue; }
            let mut t = 0.0;
            for j in 0..at.len() {
                let dh = (at[j][2] - at[i][2] + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
                let d = (dh / 0.35).powi(2) + ((at[j][1] - at[i][1]) / 0.06).powi(2) + ((at[j][0] - at[i][0]) / 0.18).powi(2);
                if d < 4.0 { t += (-d).exp() * self.s[j].w * e[j] * e[j]; }
            }
            // away from the points already there
            for p in self.p.v[PTS..].chunks(PP) {
                let dh = (at[i][2] - (p[9] as f32).to_radians() + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
                let d = (dh / 0.35).powi(2) + ((p[8] as f32 - at[i][1]) / 0.06).powi(2) + ((p[7] as f32 - at[i][0]) / 0.18).powi(2);
                t *= 1.0 - 0.9 * (-d).exp();
            }
            if t > best.0 { best = (t, i); }
        }
        let c = at[best.1];
        self.p.v.extend([2.0, 2.0, 0.0, 0.0, 55.0, 60.0, 60.0, c[0] as f64, c[1] as f64, (c[2] as f64).to_degrees()]);
    }
    /// Weighted share of the training colours well inside the tolerance.
    fn within(&self) -> f32 {
        let (_, e) = self.errors();
        self.s.iter().zip(&e).filter(|x| *x.1 < 1.7).map(|x| x.0.w).sum::<f32>() / self.s.iter().map(|s| s.w).sum::<f32>()
    }
    fn quality(&self) -> f32 {
        let (_, e) = self.errors();
        let w: f32 = self.s.iter().map(|s| s.w).sum();
        self.s.iter().zip(&e).map(|(s, e)| s.w * (e / 2.0 + ((e - 1.3) / 1.4).clamp(0.0, 1.0) * 2.0)).sum::<f32>() / w
    }
    fn replace_weakest(&mut self) {
        let full = self.p.clone();
        let mut best = (f32::MAX, 0usize);
        for k in 0..full.points() {
            self.p = full.clone();
            self.p.v.drain(PTS + k * PP..PTS + (k + 1) * PP);
            let q = self.quality();
            if q < best.0 { best = (q, k); }
        }
        self.p = full;
        self.p.v.drain(PTS + best.1 * PP..PTS + (best.1 + 1) * PP);
        self.add_point();
    }
    /// Down-weights nothing below ~2 ΔE; above it leans on the worst colours, so the share within tolerance grows.
    pub fn focus(&mut self, k: f32) {
        let (_, e) = self.errors();
        for (r, e) in self.robust.iter_mut().zip(e) {
            let t = (e / 1.5).clamp(0.3, 3.0).powf(k);
            *r = (*r * t).clamp(0.15, 12.0);
        }
        let m = self.robust.iter().sum::<f32>() / self.robust.len() as f32;
        for r in &mut self.robust { *r /= m; }
    }
}
fn pinned(i: usize) -> bool { i >= PTS && (i - PTS) % PP >= 7 }

/// The per-channel curves may dip, the master may not (LightCraft draws tones in order).
fn monotone(p: &mut Params) {
    for c in 0..4 {
        for k in 1..K {
            let i = c * K + k;
            if p.v[i] < p.v[i - 1] { p.v[i] = p.v[i - 1]; }
        }
    }
}
fn dot(a: &[f32], b: &[f32]) -> f64 {
    let (x, xr) = a.as_chunks::<8>();
    let (y, yr) = b.as_chunks::<8>();
    let mut t = 0.0f64;
    for (cx, cy) in x.chunks(64).zip(y.chunks(64)) {
        let mut s = [0.0f32; 8];
        for (u, v) in cx.iter().zip(cy) { for k in 0..8 { s[k] += u[k] * v[k]; } }
        t += s.iter().map(|v| f64::from(*v)).sum::<f64>();
    }
    t + xr.iter().zip(yr).map(|(u, v)| f64::from(u * v)).sum::<f64>()
}
fn cholesky(m: &mut [f64], g: &[f64], n: usize) -> Option<Vec<f64>> {
    for j in 0..n {
        for i in j..n {
            let mut s = m[i * n + j];
            for k in 0..j { s -= m[i * n + k] * m[j * n + k]; }
            if i == j { if s <= 0.0 { return None; } m[j * n + j] = s.sqrt(); } else { m[i * n + j] = s / m[j * n + j]; }
        }
    }
    let mut x = g.to_vec();
    for i in 0..n { for k in 0..i { x[i] -= m[i * n + k] * x[k]; } x[i] /= m[i * n + i]; }
    for i in (0..n).rev() { for k in i + 1..n { x[i] -= m[k * n + i] * x[k]; } x[i] /= m[i * n + i]; }
    x.iter().all(|v| v.is_finite()).then_some(x)
}

/// Whether the LUT is monochrome: its output's colour depends on lightness only.
pub fn is_mono(cube: &Cube) -> bool {
    let mut byl: Vec<Vec<[f32; 2]>> = vec![Vec::new(); 21];
    for b in 0..9 { for g in 0..9 { for r in 0..9 {
        let l = lab(cube.apply([r, g, b].map(|v| v as f32 / 8.0)));
        byl[(l[0] / 5.0).clamp(0.0, 20.0) as usize].push([l[1], l[2]]);
    }}}
    byl.iter().filter(|v| v.len() > 3).all(|v| {
        let m = v.iter().fold([0.0; 2], |a, x| [a[0] + x[0] / v.len() as f32, a[1] + x[1] / v.len() as f32]);
        let far = v.iter().filter(|x| (x[0] - m[0]).hypot(x[1] - m[1]) > 4.0).count();
        far * 20 <= v.len()
    })
}

pub struct Outcome { pub p: Params, pub natural: Score, pub cube: Score }

/// The colours of a photo (encoded sRGB, 8-bit RGB) as weighted samples: one per occupied cell of a 20³ grid.
pub fn photo_samples(cube: &Cube, rgb: &[u8], share: f32) -> Vec<Sample> {
    let mut m: std::collections::BTreeMap<u32, ([f32; 3], f32)> = Default::default();
    for p in rgb.chunks_exact(3) {
        let key = p.iter().fold(0u32, |k, v| k * 20 + u32::from(*v) * 20 / 256);
        let e = m.entry(key).or_default();
        for k in 0..3 { e.0[k] += f32::from(p[k]) / 255.0; }
        e.1 += 1.0;
    }
    let mut v: Vec<_> = m.into_values().collect();
    v.sort_by(|a, b| b.1.total_cmp(&a.1));
    v.truncate(700);
    let total: f32 = v.iter().map(|x| x.1.powf(0.75)).sum::<f32>().max(1.0);
    v.into_iter().map(|(c, n)| sample(c.map(|x| x / n), share * n.powf(0.75) / total, cube)).collect()
}

/// Weight of the skin colours next to the training grid.
const SKIN: f32 = 0.6;

pub fn fit(cube: &Cube, grid: usize, ends_weight: f32, photo: &[u8], progress: &mut dyn FnMut(f32)) -> Outcome {
    let (bw, jpeg) = (is_mono(cube), false);
    let mut s = training(cube, grid);
    s.extend(ends(cube, ends_weight));
    let w0: f32 = s.iter().map(|s| s.w).sum();
    let typical = include_bytes!("photocolors.bin");
    let wt: f32 = typical.chunks_exact(4).map(|p| f32::from(p[3])).sum();
    let share = if photo.len() >= 300 { 0.8 } else { 1.6 };
    s.extend(typical.chunks_exact(4).map(|p| sample([p[0], p[1], p[2]].map(|v| f32::from(v) / 255.0), share * w0 * f32::from(p[3]) / wt, cube)));
    if photo.len() >= 300 {
        s.extend(photo_samples(cube, photo, 2.0 * w0));
    }
    if cube.skin {
        // skin is what this variant is for, and few of the typical colours are skin
        let t = crate::skin::tones();
        let sum: f32 = t.iter().map(|x| x.1).sum();
        s.extend(t.into_iter().map(|(c, w)| sample(c, SKIN * w0 * w / sum, cube)));
    }
    let n = s.len();
    let mut f = Fitter { s, p: Params::neutral(bw), iter: 0, cost: 0.0, lambda: 1e-2, prior: 2e-3, robust: vec![1.0; n], progress, total: 130, patience: 3, jpeg };
    // start: the greys
    for k in 0..K {
        let g = cube.apply([KX[k] as f32; 3]);
        for c in 0..3 { f.p.v[(c + 1) * K + k] = f64::from(g[c]); }
    }
    monotone(&mut f.p);
    f.run(16);
    f.prior = 3e-4;
    for round in 0..4 {
        f.add_point();
        f.add_point();
        f.lambda = f.lambda.max(1e-3);
        f.run(if round == 3 { 14 } else { 8 });
    }
    f.prior = 3e-5;
    let val = holdout(cube, 4000, true);
    let mut best: Option<(f32, Params)> = None;
    f.patience = 4;
    for turn in 0..9 {
        f.lambda = 1e-3;
        f.run(9);
        // choose on the training colours: weighted share outside tolerance plus the mean
        let q = f.quality();
        if best.as_ref().is_none_or(|b| q < b.0) { best = Some((q, f.p.clone())); }
        if f.within() > 0.997 && turn >= 1 { break; }
        // the two least useful Point Colors move to where the error is now
        if turn < 5 {
            if let Some(b) = &best { f.p = b.1.clone(); }
            f.replace_weakest();
            if turn % 2 == 1 { f.replace_weakest(); }
        } else { f.focus(0.5); }
    }
    let p = best.map_or_else(|| f.p.clone(), |b| b.1);
    let st = Stages::new(&p.settings());
    (f.progress)(1.0);
    Outcome { natural: score(&st, &val), cube: score(&st, &holdout(cube, 4000, false)), p }
}

/// How well the roll-offs follow the LUT.
pub fn ends_score(cube: &Cube, s: &lightcraft_develop::DevelopSettings) -> Score { score(&Stages::new(s), &ends(cube, 1.0)) }
/// One number to choose between fits of the same LUT, lower is better: common colours, the roll-offs, their worst parts.
pub fn rank(cube: &Cube, s: &lightcraft_develop::DevelopSettings) -> f32 {
    let (t, e) = (typical_score(cube, s), ends_score(cube, s));
    t.mean + e.mean + 0.25 * e.p95 + 0.1 * (100.0 - t.within2) + if cube.skin { 0.5 * skin_score(cube, s).mean } else { 0.0 }
}
/// The score on the built-in set of photo colours, each counted by how common it is.
pub fn typical_score(cube: &Cube, s: &lightcraft_develop::DevelopSettings) -> Score {
    let st = Stages::new(s);
    let mut d = Vec::new();
    for p in include_bytes!("photocolors.bin").chunks_exact(4) {
        let c = [p[0], p[1], p[2]].map(|v| f32::from(v) / 255.0);
        let e = de2000(lab_lin(st.all(to_working(c))), lab(cube.apply(c)));
        d.extend(std::iter::repeat_n(e, usize::from(p[3])));
    }
    of(&mut d)
}

/// How close the settings come to the LUT on skin.
pub fn skin_score(cube: &Cube, s: &lightcraft_develop::DevelopSettings) -> Score {
    let st = Stages::new(s);
    of(&mut crate::skin::tones().iter().map(|(c, _)| de2000(lab_lin(st.all(to_working(*c))), lab(cube.apply(*c)))).collect::<Vec<f32>>())
}
