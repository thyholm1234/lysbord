//! More detail in the brightest tones, for a LUT: a tone curve before the look. The light tones go down and white stays, so the steps between
//! them grow. The preset uses LightCraft's Highlights instead, which also follows the surroundings in the photo; the curve is set to match it on a RAW.
use crate::{color::{dec, enc, lab_lin}, cube::Cube};

fn smooth(a: f32, b: f32, x: f32) -> f32 { let t = ((x - a) / (b - a)).clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) }
/// CIE lightness in and out.
fn curve(l: f32) -> f32 { l - 5.0 * smooth(45.0, 80.0, l) * (1.0 - smooth(84.0, 100.0, l)) }
/// The photo's colour (encoded) as the look gets it: darker by one factor for all channels, so its colour stays.
pub fn before(rgb: [f32; 3]) -> [f32; 3] {
    let c = rgb.map(dec);
    let l = lab_lin(c)[0];
    if l <= 45.0 { return rgb; }
    let k = ((curve(l) + 16.0) / (l + 16.0)).powi(3);
    c.map(|v| enc(v * k))
}
/// The LUT with the curve in front of it.
pub fn recover(cube: &Cube) -> Cube {
    let n = 49;
    let at = |i: usize| i as f32 / (n - 1) as f32;
    let data = (0..n * n * n).map(|i| cube.apply(before([at(i % n), at(i / n % n), at(i / n / n)]))).collect();
    Cube { title: cube.title.clone(), size: n, min: [0.0; 3], max: [1.0; 3], data, one_d: false, skin: cube.skin }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::color::{de2000, lab};
    fn plain() -> Cube { Cube { title: String::new(), size: 2, min: [0.0; 3], max: [1.0; 3], one_d: false, skin: false, data: (0..8).map(|i| [i & 1, i >> 1 & 1, i >> 2].map(|v| v as f32)).collect() } }
    #[test]
    fn tones_keep_their_order_and_ends() {
        for i in 0..1000 { let l = i as f32 / 10.0; assert!(curve(l + 0.1) - curve(l) > 0.05, "{l}"); }
        for v in [0.0, 0.3, 1.0] { assert!((before([v; 3])[0] - v).abs() < 1e-4, "{v}"); }
        let slope = |l: f32| curve(l + 1.0) - curve(l);
        assert!(slope(90.0) > 1.3);
    }
    #[test]
    fn the_table_is_fine_enough() {
        let c = recover(&plain());
        let mut worst = 0.0f32;
        for i in 0..20_000u32 {
            let r = |k: u32| ((i * 3 + k).wrapping_mul(2_654_435_761) >> 8) as f32 / 16_777_216.0;
            let x = [r(0), r(1), r(2)];
            worst = worst.max(de2000(lab(c.apply(x)), lab(before(x))));
        }
        assert!(worst < 0.8, "{worst}");
    }
}
