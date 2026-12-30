//! The grain of real films, from the makers' granularity data (Spectral Film LUT by Jan Lohse, MIT; worked out by library/grain.py).
use serde::Deserialize;
use std::sync::LazyLock;

#[derive(Deserialize)]
pub struct Film {
    pub name: String,
    /// black-and-white
    pub mono: bool,
    /// of the frame, in mm
    pub width: f32,
    /// for tones from black to white: how the grain of the red, green and blue layers shows in red, green and blue (by rows), at 100 pixels per mm
    pub tone: Vec<[f32; 9]>,
}
pub static FILMS: LazyLock<Vec<Film>> = LazyLock::new(|| serde_json::from_str(include_str!("films.json")).expect("films.json"));
pub fn find(name: &str) -> Option<&'static Film> { FILMS.iter().find(|f| f.name.eq_ignore_ascii_case(name)) }

/// The filter that turns white noise into grain, for pixels of `pixel` mm: n × n, summing to 1, so wide areas vary as the data say.
/// The noise-power spectrum is two Gaussians for crystals of 6 µm that differ in size, as in Spectral Film LUT, after Stephenson and Saunders,
/// Simulating Film Grain using the Noise-Power Spectrum.
pub fn kernel(pixel: f32) -> (Vec<f32>, usize) {
    const SPREAD: f32 = 0.3;
    let middle = (0.006f32).ln() - 0.5 * SPREAD * SPREAD;
    let (small, large) = ((middle - SPREAD).exp(), (middle + SPREAD).exp());
    const SMALL_SHARE: f32 = 0.274_253;              // of the area: the normal distribution at -2 · SPREAD
    let n = ((3.0 * large / pixel).ceil() as usize | 1).clamp(5, 41);
    let half = (n / 2) as i32;
    let at = |f: i32| f as f32 / (n as f32 * pixel);
    let power = |f2: f32| { let g = |d: f32| (-(std::f32::consts::PI * d).powi(2) * f2).exp(); (SMALL_SHARE * g(small) + (1.0 - SMALL_SHARE) * g(large)).sqrt() };
    let cos: Vec<f32> = (0..n).map(|i| (std::f32::consts::TAU * i as f32 / n as f32).cos()).collect();
    let wave = |a: i32, b: i32| cos[(a * b).rem_euclid(n as i32) as usize];
    let mut k = Vec::with_capacity(n * n);
    for y in -half..=half { for x in -half..=half {
        let mut s = 0.0;
        for v in -half..=half { for u in -half..=half { s += power(at(u).powi(2) + at(v).powi(2)) * wave(u, x) * wave(v, y); } }
        k.push(s);
    }}
    let sum: f32 = k.iter().sum();
    k.iter_mut().for_each(|v| *v /= sum);
    (k, n)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_film_is_whole() {
        assert!(FILMS.len() >= 39);
        for f in FILMS.iter() {
            assert!(f.tone.len() == 33 && f.tone.iter().flatten().all(|v| v.is_finite() && v.abs() < 0.5) && f.width > 20.0, "{}", f.name);
            if f.mono { assert!(f.tone.iter().all(|t| t[0] == t[3] && t[1] == 0.0), "{}", f.name); }
        }
        let mid = |n: &str| find(n).unwrap().tone[16][4].abs();
        assert!(mid("kodak ektar 100") < mid("Kodak Portra 400") && mid("Kodak Portra 400") < mid("Kodak Portra 800 @3200"));
    }
    #[test]
    fn larger_pixels_blur_less() {
        let rest = |p: f32| kernel(p).0.iter().map(|v| v * v).sum::<f32>().sqrt();
        assert!(rest(0.02) > 0.9 && rest(0.005) < 0.8 && rest(0.001) < 0.25, "{} {} {}", rest(0.02), rest(0.005), rest(0.001));
        // where the pixels are much smaller than the crystals, half the pixel is half the deviation
        assert!((rest(0.001) / rest(0.002) - 0.5).abs() < 0.08, "{}", rest(0.001) / rest(0.002));
    }
}
