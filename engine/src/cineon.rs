//! Print-film LUTs for a scanned negative (Cineon log in, Rec.709 gamma 2.4 out), such as those that come with DaVinci
//! Resolve, turned into LUTs for a finished picture: back to scene light, exposed so middle grey stays middle grey, into log.
use crate::{color, cube::Cube, model};
use lightcraft_pipeline::{default_tone, light_v3::prophoto_matrices};

fn mul(m: &[[f32; 3]; 3], d: [f32; 3]) -> [f32; 3] { std::array::from_fn(|r| m[r][0] * d[0] + m[r][1] * d[1] + m[r][2] * d[2]) }

/// Linear light (1 = code 685) to Cineon's log, 0..1.
fn log(v: f32) -> f32 {
    let off = 10f32.powf((95.0 - 685.0) * 0.002 / 0.6);
    ((685.0 + (v.max(0.0) * (1.0 - off) + off).log10() * 300.0) / 1023.0).clamp(0.0, 1.0)
}

/// Encoded sRGB to scene-linear sRGB, through the inverse of LightCraft's default tone curve (hue-preserving, as it is applied).
struct Scene { inv: Vec<f32>, to: [[f32; 3]; 3], from: [[f32; 3]; 3] }
impl Scene {
    fn new() -> Option<Scene> {
        let c = default_tone::curve(0.0)?;
        let (to, from) = prophoto_matrices();
        let inv = (0..=4096).map(|i| {
            let y = i as f32 / 4096.0 * 0.996;
            let (mut a, mut b) = (0f32, 16f32);
            for _ in 0..40 { let m = (a + b) / 2.0; if c.apply(m) < y { a = m } else { b = m } }
            (a + b) / 2.0
        }).collect();
        Some(Scene { inv, to, from })
    }
    fn at(&self, y: f32) -> f32 { let p = y.clamp(0.0, 1.0) * 4096.0; let i = (p as usize).min(4095); self.inv[i] + (self.inv[i + 1] - self.inv[i]) * (p - i as f32) }
    fn light(&self, rgb: [f32; 3]) -> [f32; 3] {
        let p = mul(&self.to, model::to_working(rgb)).map(|v| v.max(0.0));
        let (hi, lo) = (p[0].max(p[1]).max(p[2]), p[0].min(p[1]).min(p[2]));
        let (a, b) = (self.at(hi), self.at(lo));
        let q = if hi > lo { p.map(|v| b + (a - b) * (v - lo) / (hi - lo)) } else { [a; 3] };
        mul(model::from_working(), mul(&self.from, q))
    }
}

pub fn finished(cube: &Cube) -> Option<Cube> {
    let s = Scene::new()?;
    let look = |c: [f32; 3], g: f32| cube.apply(s.light(c).map(|v| log(v * g))).map(|v| color::enc(v.max(0.0).powf(2.4)));
    let (mut a, mut b) = (-3f32, 3f32);
    for _ in 0..24 {
        let m = (a + b) / 2.0;
        let o = look([0.5; 3], m.exp2());
        if 0.2126 * o[0] + 0.7152 * o[1] + 0.0722 * o[2] < 0.5 { a = m } else { b = m }
    }
    let (n, g) = (49usize, ((a + b) / 2.0).exp2());
    let at = |i: usize| i as f32 / (n - 1) as f32;
    let data = (0..n * n * n).map(|i| look([at(i % n), at(i / n % n), at(i / n / n)], g)).collect();
    Some(Cube { title: cube.title.clone(), size: n, min: [0.0; 3], max: [1.0; 3], data, one_d: false, skin: false })
}
