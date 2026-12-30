//! True skin: a LUT that leaves the photo's own skin colours alone. Lightness still follows the look.
use crate::{color, cube::Cube, fit};

fn smooth(a: f32, b: f32, x: f32) -> f32 { let t = ((x - a) / (b - a)).clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) }

/// How much a colour of the photo (CIELab) can be skin, light or dark: 0..1.
pub fn likely(lab: [f32; 3]) -> f32 {
    let (c, h) = (lab[1].hypot(lab[2]), lab[2].atan2(lab[1]).to_degrees());
    (1.0 - smooth(17.0, 38.0, (h - 54.0).abs())) * smooth(3.0, 13.0, c) * (1.0 - smooth(38.0, 58.0, c)) * smooth(6.0, 20.0, lab[0])
}

fn unlab(l: [f32; 3]) -> [f32; 3] {
    let fy = (l[0] + 16.0) / 116.0;
    let f = |t: f32| if t > 6.0 / 29.0 { t * t * t } else { 3.0 * (6.0f32 / 29.0).powi(2) * (t - 4.0 / 29.0) };
    let (x, y, z) = (0.95047 * f(fy + l[1] / 500.0), f(fy), 1.08883 * f(fy - l[2] / 200.0));
    [3.240_454_2 * x - 1.537_138_5 * y - 0.498_531_4 * z, -0.969_266 * x + 1.876_010_8 * y + 0.041_556 * z, 0.055_643_4 * x - 0.204_025_9 * y + 1.057_225_2 * z]
        .map(|v| color::enc(v.clamp(0.0, 1.0)))
}

/// What the look gives `rgb` when skin keeps its colour.
pub fn keep(cube: &Cube, rgb: [f32; 3]) -> [f32; 3] {
    let o = cube.apply(rgb);
    let (i, l) = (color::lab(rgb), color::lab(o));
    let w = likely(i);
    if w <= 0.0 { return o; }
    // a darker or lighter tone of the same skin is a little less or more colourful
    let k = (l[0].max(1.0) / i[0].max(1.0)).sqrt().clamp(0.6, 1.25);
    unlab([l[0], l[1] + w * (i[1] * k - l[1]), l[2] + w * (i[2] * k - l[2])])
}

/// The LUT with skin kept. A black-and-white LUT is left as it is.
pub fn protect(cube: &Cube) -> Cube {
    if fit::is_mono(cube) { return cube.clone(); }
    let n = cube.size.clamp(33, 49);
    let n = if cube.one_d { 33 } else { n };
    let at = |i: usize| i as f32 / (n - 1) as f32;
    let data = (0..n * n * n).map(|i| keep(cube, [at(i % n), at(i / n % n), at(i / n / n)])).collect();
    Cube { title: cube.title.clone(), size: n, min: [0.0; 3], max: [1.0; 3], data, one_d: false, skin: true }
}

/// Skin colours from the lightest to the darkest, to fit and to measure on.
pub fn tones() -> Vec<([f32; 3], f32)> {
    let mut v = Vec::new();
    for l in 0..12 { for c in 0..6 { for h in 0..7 {
        let (l, c, h) = (22.0 + 6.0 * l as f32, 12.0 + 5.0 * c as f32, (36.0 + 6.0 * h as f32).to_radians());
        let lab = [l, c * h.cos(), c * h.sin()];
        let (rgb, w) = (unlab(lab), likely(lab));
        if w > 0.5 && color::de2000(color::lab(rgb), lab) < 0.5 { v.push((rgb, w)); }
    }}}
    v
}
