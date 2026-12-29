//! The parameter vector, LightCraft settings from it, and LightCraft's per-pixel colour stages.
use craft_develop::finish::gamut_map_to;
use lightcraft_color::perceptual::{oklab_from_2020, oklab_to_2020};
use lightcraft_develop::{DevelopSettings, PointColor, Wheel};
use lightcraft_geom::Point;
use lightcraft_pipeline::{OutputSpace, colorops::ColorOps, curve_stage::CurveStage, grading_stage::GradingStage, mixer_stage::MixerStage};

pub const KX: [f64; 16] = [0.0, 0.03, 0.06, 0.10, 0.15, 0.21, 0.28, 0.36, 0.44, 0.52, 0.60, 0.68, 0.76, 0.84, 0.92, 1.0];
pub const K: usize = KX.len();
pub const CURVE: usize = 0;
pub const MIX: usize = 4 * K;
/// 24 mixer values
pub const COL: usize = MIX + 24;
/// vibrance, saturation
pub const GRD: usize = COL + 2;
/// four wheels × (a, b, lum), blending, balance
/// six off-diagonal terms of the channel mixer (rows keep their sum, so greys stay grey), refine saturation
pub const EXT: usize = GRD + 14;
pub const PTS: usize = EXT + 7;
pub const PP: usize = 10;
pub const MAXP: usize = 8;

#[derive(Clone)]
pub struct Params {
    pub v: Vec<f64>,
    pub bw: bool,
}

pub fn step(i: usize) -> f64 {
    if i < MIX { 0.002 } else if (EXT..EXT + 6).contains(&i) { 0.2 } else if i < PTS { 0.5 } else {
        match (i - PTS) % PP { 7 => 0.003, 8 => 0.002, 9 => 0.5, _ => 0.5 }
    }
}
/// Size of a "typical" change, for the prior and for scaling the normal equations.
pub fn scale(i: usize) -> f64 {
    if i < MIX { 0.06 } else if (EXT..EXT + 6).contains(&i) { 8.0 } else if i < PTS { 25.0 } else {
        match (i - PTS) % PP { 7 => 0.15, 8 => 0.05, 9 => 25.0, _ => 35.0 }
    }
}
pub fn bounds(i: usize) -> (f64, f64) {
    if i < MIX { (0.0, 1.0) } else if i < PTS {
        if (EXT..EXT + 6).contains(&i) { (-60.0, 60.0) } else if i == GRD + 12 || i == EXT + 6 { (0.0, 100.0) } else if i >= GRD && i < GRD + 12 && (i - GRD) % 3 != 2 { (-70.0, 70.0) } else { (-100.0, 100.0) }
    } else {
        match (i - PTS) % PP { 0..=3 => (-100.0, 100.0), 4..=6 => (0.0, 100.0), 7 => (0.0, 1.0), 8 => (0.0, 0.37), _ => (-720.0, 720.0) }
    }
}

impl Params {
    pub fn neutral(bw: bool) -> Params {
        let mut v = vec![0.0; PTS];
        for c in 0..4 {
            for k in 0..K { v[c * K + k] = KX[k]; }
        }
        v[GRD + 12] = 50.0;
        v[EXT + 6] = 100.0;
        Params { v, bw }
    }
    pub fn points(&self) -> usize { (self.v.len() - PTS) / PP }

    pub fn settings(&self) -> DevelopSettings {
        let v = &self.v;
        let mut s = DevelopSettings::default();
        let c = |n: usize| (0..K).map(|k| Point { x: KX[k], y: v[n * K + k].clamp(0.0, 1.0) }).collect::<Vec<_>>();
        s.curve.master = c(0);
        s.curve.red = c(1);
        s.curve.green = c(2);
        s.curve.blue = c(3);
        let m = &v[MIX..];
        // (monochrome looks: Saturation −100 after the mixer and Point Color, which then set the greys; far more
        // control than the eight B&W sliders)
        let x = &mut s.mixer;
        for (k, r) in [&mut x.red, &mut x.orange, &mut x.yellow, &mut x.green, &mut x.aqua, &mut x.blue, &mut x.purple, &mut x.magenta].into_iter().enumerate() {
            (r.hue, r.sat, r.lum) = (m[k * 3], m[k * 3 + 1], m[k * 3 + 2]);
        }
        s.color.vibrance = if self.bw { 0.0 } else { v[COL] };
        s.color.saturation = if self.bw { -100.0 } else { v[COL + 1] };
        let w = |k: usize| {
            let (a, b, l) = (v[GRD + k * 3], v[GRD + k * 3 + 1], v[GRD + k * 3 + 2]);
            Wheel { hue: b.atan2(a).to_degrees().rem_euclid(360.0), sat: a.hypot(b).min(100.0), lum: l }
        };
        s.grading.shadows = w(0);
        s.grading.midtones = w(1);
        s.grading.highlights = w(2);
        s.grading.global = w(3);
        s.grading.blending = v[GRD + 12];
        s.grading.balance = v[GRD + 13];
        s.curve.refine_saturation = v[EXT + 6];
        let e = &v[EXT..EXT + 6];
        if e.iter().any(|x| *x != 0.0) {
            let c = &mut s.channel_mixer;
            (c.red.green, c.red.blue, c.green.red, c.green.blue, c.blue.red, c.blue.green) = (e[0], e[1], e[2], e[3], e[4], e[5]);
            c.red.red = 100.0 - e[0] - e[1];
            c.green.green = 100.0 - e[2] - e[3];
            c.blue.blue = 100.0 - e[4] - e[5];
        }
        for p in v[PTS..].chunks(PP) {
            s.point_colors.push(PointColor {
                hue_shift: p[0], sat_shift: p[1], lum_shift: p[2], variance: p[3], hue_range: p[4], sat_range: p[5], lum_range: p[6],
                lum: p[7], chroma: p[8], hue: p[9].rem_euclid(360.0), range: 70.0,
            });
        }
        round(&mut s);
        s
    }
}

/// The precision written to the preset (finer than the sliders show).
fn round(s: &mut DevelopSettings) {
    let r = |v: &mut f64, k: f64| *v = (*v * k).round() / k;
    for c in [&mut s.curve.master, &mut s.curve.red, &mut s.curve.green, &mut s.curve.blue] {
        for p in c.iter_mut() { r(&mut p.y, 100000.0); }
    }
    for p in &mut s.point_colors { r(&mut p.lum, 100000.0); r(&mut p.chroma, 100000.0); r(&mut p.hue, 1000.0); }
}

/// LightCraft's stages for one set of settings, in render order.
pub struct Stages {
    pub matrix: Option<[[f32; 3]; 3]>,
    pub mixer: Option<std::sync::Arc<MixerStage>>,
    pub curve: Option<CurveStage>,
    pub ops: ColorOps,
    pub grading: Option<GradingStage>,
}
impl Stages {
    pub fn new(s: &DevelopSettings) -> Stages {
        let mut ops = ColorOps::new(s);
        ops.measured_grading = None;
        Stages { matrix: lightcraft_pipeline::colorops::scene_colour_matrix(s), mixer: MixerStage::new(s).map(std::sync::Arc::new), curve: CurveStage::new(s), ops, grading: GradingStage::new(s) }
    }
    /// The stages for `s`, which differs from `self`'s settings in parameter `i` only: the mixer's table is costly to
    /// build, so it is kept when `i` leaves it alone.
    pub fn changed(&self, s: &DevelopSettings, i: usize) -> Stages {
        if (MIX..COL).contains(&i) || (EXT..EXT + 6).contains(&i) { return Stages::new(s); }
        let mut ops = ColorOps::new(s);
        ops.measured_grading = None;
        Stages { matrix: self.matrix, mixer: self.mixer.clone(), curve: CurveStage::new(s), ops, grading: GradingStage::new(s) }
    }
    pub fn s0(&self, d: [f32; 3]) -> [f32; 3] {
        let d = match &self.matrix { Some(m) => lightcraft_pipeline::colorops::calibrate(d, Some(m), 0.0), None => d };
        self.mixer.as_ref().map_or(d, |m| m.apply(d))
    }
    pub fn s1(&self, d: [f32; 3]) -> [f32; 3] { self.curve.as_ref().map_or(d, |m| m.apply(d)) }
    pub fn s2(&self, d: [f32; 3]) -> [f32; 3] { self.ops.apply(d, 0.0, 0.0) }
    pub fn s3(&self, d: [f32; 3]) -> [f32; 3] { self.grading.as_ref().map_or(d, |g| oklab_to_2020(g.apply(oklab_from_2020(d)))) }
    /// Linear Rec.2020 → linear sRGB, gamut mapped as the render does.
    pub fn out(d: [f32; 3]) -> [f32; 3] {
        let m = from_working();
        let r = std::array::from_fn(|i| m[i][0] * d[0] + m[i][1] * d[1] + m[i][2] * d[2]);
        gamut_map_to(r, OutputSpace::Srgb.luma(), 1.0).0.map(|v| v.clamp(0.0, 1.0))
    }
    pub fn all(&self, d: [f32; 3]) -> [f32; 3] { Self::out(self.s3(self.s2(self.s1(self.s0(d))))) }
}
pub fn from_working() -> &'static [[f32; 3]; 3] {
    static M: std::sync::OnceLock<[[f32; 3]; 3]> = std::sync::OnceLock::new();
    M.get_or_init(|| OutputSpace::Srgb.from_working())
}
/// Encoded sRGB → LightCraft's working space.
pub fn to_working(e: [f32; 3]) -> [f32; 3] {
    static M: std::sync::OnceLock<[[f64; 3]; 3]> = std::sync::OnceLock::new();
    let m = M.get_or_init(|| lightcraft_color::Mat3(from_working().map(|r| r.map(f64::from))).inverse().map_or([[0.0; 3]; 3], |x| x.0));
    let c = e.map(|v| f64::from(crate::color::dec(v)));
    std::array::from_fn(|i| (m[i][0] * c[0] + m[i][1] * c[1] + m[i][2] * c[2]) as f32)
}

// ---- The same arithmetic, faster: transfer curves through tables and OkLab kept between stages. Used while fitting;
// scores and pictures use the exact stages above.
const EN: usize = 4096;
struct Tables { enc: Vec<f32>, dec: Vec<f32>, to: [[f32; 3]; 3], from: [[f32; 3]; 3] }
fn tables() -> &'static Tables {
    static T: std::sync::OnceLock<Tables> = std::sync::OnceLock::new();
    T.get_or_init(|| {
        let (to, from) = lightcraft_pipeline::light_v3::prophoto_matrices();
        Tables {
            // over the square root: the encoded value is nearly linear in it
            enc: (0..=EN).map(|i| { let q = i as f32 / EN as f32; crate::color::enc(q * q) }).collect(),
            dec: (0..=EN).map(|i| crate::color::dec(i as f32 / EN as f32)).collect(),
            to, from,
        }
    })
}
#[inline]
fn at(t: &[f32], x: f32) -> f32 {
    let p = x.clamp(0.0, 1.0) * EN as f32;
    let i = (p as usize).min(EN - 1);
    t[i] + (t[i + 1] - t[i]) * (p - i as f32)
}
#[inline]
fn mul(m: &[[f32; 3]; 3], d: [f32; 3]) -> [f32; 3] { std::array::from_fn(|r| m[r][0] * d[0] + m[r][1] * d[1] + m[r][2] * d[2]) }

impl Stages {
    #[inline]
    pub fn f1(&self, d: [f32; 3]) -> [f32; 3] {
        let Some(c) = &self.curve else { return d };
        if c.refine < 1.0 { return c.apply_preview(d); }
        let t = tables();
        let p = mul(&t.to, d);
        let pc = p.map(|v| v.clamp(0.0, 1.0));
        let e = pc.map(|v| at(&t.enc, v.sqrt()));
        let (mut hi, mut lo) = (0, 0);
        for k in 1..3 { if e[k] > e[hi] { hi = k; } if e[k] < e[lo] { lo = k; } }
        let (la, lb) = (at(&t.dec, c.base.eval(e[hi])), at(&t.dec, c.base.eval(e[lo])));
        let (pa, pb) = (pc[hi], pc[lo]);
        let q: [f32; 3] = std::array::from_fn(|k| {
            let u = if pa > pb { (pc[k] - pb) / (pa - pb) } else { 1.0 };
            let b = (lb + (la - lb) * u).clamp(0.0, 1.0);
            at(&t.dec, c.chan[k].eval(at(&t.enc, b.sqrt()))) + (p[k] - 1.0).max(0.0) + p[k].min(0.0)
        });
        mul(&t.from, q)
    }
    #[inline]
    pub fn lch(d: [f32; 3]) -> [f32; 3] { lightcraft_color::perceptual::lab_to_lch(oklab_from_2020(d)) }
    /// Point Color, Vibrance, Saturation on OkLCh.
    #[inline]
    pub fn f2(&self, lch: [f32; 3]) -> [f32; 3] {
        use std::f32::consts::{PI, TAU};
        let o = &self.ops.ops;
        let [mut l, mut c, mut h] = lch;
        for p in &o.points { [l, c, h] = p.apply([l, c, h]); }
        if o.vibrance != 0.0 {
            let low = 1.0 - (c / 0.22).clamp(0.0, 1.0);
            let a = (h - o.skin + PI).rem_euclid(TAU) - PI;
            let skin = if o.vibrance > 0.0 { 1.0 - 0.6 * (-(a / 0.35).powi(2)).exp() } else { 1.0 };
            c *= (1.0 + o.vibrance * low * low * skin * 1.2).max(0.0);
        }
        [l, c * (1.0 + o.saturation).max(0.0), h]
    }
    /// Colour Grading and the way out, from OkLCh.
    #[inline]
    pub fn f3(&self, lch: [f32; 3]) -> [f32; 3] {
        let (s, c) = lch[2].sin_cos();
        let lab = [lch[0], lch[1] * c, lch[1] * s];
        Self::out(oklab_to_2020(match &self.grading { Some(g) => g.apply(lab), None => lab }))
    }
    pub fn fast(&self, d: [f32; 3]) -> [f32; 3] { self.f3(self.f2(Self::lch(self.f1(self.s0(d))))) }
}

pub fn encode(v: f32) -> f32 { at(&tables().enc, v.max(0.0).sqrt()) }
