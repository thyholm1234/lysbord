//! The grain itself: a tile of grain at the picture's scale, laid out in overlapping cells that each read another part
//! of the tile, so no pattern repeats. Strength follows the tones: none in pure black and white.
use crate::film::{Film, find, kernel};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};

/// Sizes are for a picture this long, so every camera gets the same look.
pub const REFERENCE: f32 = 6000.0;
const TILE: usize = 1024;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// a film's own grain, by its name in films.json. Then 50 is its strength, 1 its size, and 100 its colour, shadows and highlights
    pub film: Option<String>,
    /// a scan of grain; neither: made here
    pub scan: Option<std::path::PathBuf>,
    /// 0..100
    pub amount: f32,
    /// made grain: its width in pixels; a scan: 1 is one of its pixels to one of the picture's
    pub size: f32,
    /// 0..100: grey to separate grain in red, green and blue
    pub colour: f32,
    /// 0..200 %, against the midtones
    pub shadows: f32,
    pub highlights: f32,
    pub seed: u32,
}
impl Settings {
    pub fn film(&self) -> Option<&'static Film> { find(self.film.as_deref()?) }
    pub fn of_film(f: &Film, seed: u32) -> Settings { Settings { film: Some(f.name.clone()), scan: None, amount: 50.0, size: 1.0, colour: if f.mono { 0.0 } else { 100.0 }, shadows: 100.0, highlights: 100.0, seed } }
}
impl Default for Settings {
    fn default() -> Self { Settings { film: None, scan: None, amount: 30.0, size: 1.4, colour: 0.0, shadows: 70.0, highlights: 40.0, seed: 1 } }
}

pub struct Tile { w: usize, h: usize, cell: usize, data: Vec<f32>, /// for a film: what the deviation 1 of the tile stands for, against the table
    gain: f32 }

fn hash(mut x: u32) -> u32 { x ^= x >> 16; x = x.wrapping_mul(0x7feb_352d); x ^= x >> 15; x = x.wrapping_mul(0x846c_a68b); x ^ x >> 16 }
fn mix(a: u32, b: u32) -> u32 { hash(a ^ b.wrapping_mul(0x9e37_79b9).rotate_left(13)) }

/// Mean 0, deviation 1, dust and scratches held in.
fn normal(v: &mut [f32]) -> f32 {
    let mut first = 0.0;
    for pass in 0..2 {
        let n = v.len() as f32;
        let m = v.par_iter().sum::<f32>() / n;
        let s = (v.par_iter().map(|x| (x - m).powi(2)).sum::<f32>() / n).sqrt();
        if pass == 0 { first = s; }
        v.par_iter_mut().for_each(|x| *x = ((*x - m) / s.max(1e-9)).clamp(-4.0, 4.0));
    }
    first
}
/// Rows, then columns. `wrap`: the edges meet, else the outermost pixels go on.
fn convolve(v: &[f32], w: usize, h: usize, k: &[f32], wrap: bool) -> Vec<f32> {
    let r = k.len() / 2;
    let pass = |v: &[f32], w: usize| {      // along rows, turned a quarter so that two passes turn it back
        let h = v.len() / w;
        let mut o = vec![0.0; v.len()];
        o.par_chunks_mut(h).enumerate().for_each(|(x, col)| for (y, o) in col.iter_mut().enumerate() {
            let at = |i: usize| if wrap { (x + i + w * (1 + r / w) - r) % w } else { (x + i).saturating_sub(r).min(w - 1) };
            *o = k.iter().enumerate().map(|(i, k)| k * v[y * w + at(i)]).sum();
        });
        o
    };
    pass(&pass(v, w), h)
}
fn blur(v: &[f32], w: usize, h: usize, sigma: f32, wrap: bool) -> Vec<f32> {
    if sigma < 0.2 { return v.to_vec(); }
    let r = (sigma * 3.0).ceil() as i32;
    let mut k: Vec<f32> = (-r..=r).map(|i| (-0.5 * (i as f32 / sigma).powi(2)).exp()).collect();
    let s: f32 = k.iter().sum();
    k.iter_mut().for_each(|x| *x /= s);
    convolve(v, w, h, &k, wrap)
}

fn white(seed: u32, salt: u32) -> Vec<f32> {
    (0..(TILE * TILE) as u32).into_par_iter().map(|i| {
        let u = |k| (mix(mix(seed, salt + k), i) as f32 + 0.5) / 4_294_967_296.0;
        (-2.0 * u(0).max(1e-9).ln()).sqrt() * (std::f32::consts::TAU * u(1)).cos()
    }).collect()
}

impl Tile {
    /// `density`: the picture's pixels per mm of film. The grain of a pixel grows with it (Selwyn), and the crystals even it out again.
    fn film(density: f32, seed: u32) -> Tile {
        let (k, n) = kernel(1.0 / density);
        let v = white(seed, 1);
        let mut data = vec![0.0; TILE * TILE];
        data.par_chunks_mut(TILE).enumerate().for_each(|(y, row)| for j in 0..n {
            let from = &v[(y + j + TILE - n / 2) % TILE * TILE..][..TILE];
            for (i, k) in k[j * n..][..n].iter().enumerate() {
                let by = (i + TILE - n / 2) % TILE;
                for (o, v) in row[..TILE - by].iter_mut().zip(&from[by..]) { *o += k * v; }
                for (o, v) in row[TILE - by..].iter_mut().zip(from) { *o += k * v; }
            }
        });
        let rest = normal(&mut data);
        Tile { w: TILE, h: TILE, cell: 256, data, gain: rest * density / 100.0 }
    }
    /// `scan`: brightness 0..1 and its width, already read. `long`: the picture's long side.
    pub fn new(s: &Settings, scan: Option<&(Vec<f32>, usize)>, long: usize) -> Result<Tile, String> {
        if let Some(f) = s.film() { return Ok(Tile::film(long as f32 / f.width * s.size, s.seed)); }
        let scale = s.size * long as f32 / REFERENCE;
        match scan { Some((v, w)) => Tile::scanned(v, *w, scale), None => Ok(Tile::made(scale, s.seed)) }
    }
    fn made(width: f32, seed: u32) -> Tile {
        let white = |salt| white(seed, salt);
        // single crystals, and the clumps they gather in
        let (mut fine, mut clump) = (blur(&white(1), TILE, TILE, width * 0.42, true), blur(&white(7), TILE, TILE, width * 1.1, true));
        normal(&mut fine);
        normal(&mut clump);
        let mut data: Vec<f32> = fine.par_iter().zip(&clump).map(|(f, c)| { let g = 0.9 * f + 0.42 * c; g - 0.1 * g * g }).collect();
        normal(&mut data);
        Tile { w: TILE, h: TILE, cell: 256, data, gain: 1.0 }
    }
    fn scanned(v: &[f32], w: usize, scale: f32) -> Result<Tile, String> {
        let h = v.len() / w.max(1);
        // no more of the scan than a tile of 2048 needs, from its middle
        let need = ((2048.0 / scale) as usize).max(64);
        let (cw, ch) = (w.min(need), h.min(need));
        let (x0, y0) = ((w - cw) / 2, (h - ch) / 2);
        let part: Vec<f32> = (0..ch).flat_map(|y| v[(y0 + y) * w + x0..][..cw].iter().copied()).collect();
        // uneven light and any picture in it go; the grain stays
        let base = blur(&part, cw, ch, 12.0, false);
        let flat: Vec<f32> = part.iter().zip(&base).map(|(a, b)| a - b).collect();
        let (tw, th) = ((cw as f32 * scale).round() as u32, (ch as f32 * scale).round() as u32);
        if tw < 96 || th < 96 { return Err("Kornbilledet er for lille. Brug et på mindst 500 × 500 punkter, eller gør kornet større.".into()); }
        let img = image::ImageBuffer::<image::Luma<f32>, _>::from_raw(cw as u32, ch as u32, flat).ok_or("korn")?;
        let mut data = image::imageops::resize(&img, tw, th, if scale < 1.0 { image::imageops::FilterType::Triangle } else { image::imageops::FilterType::CatmullRom }).into_raw();
        if normal(&mut data) < 2e-4 { return Err("Der er intet korn at finde i billedet.".into()); }
        let (w, h) = (tw as usize, th as usize);
        Ok(Tile { w, h, cell: (w.min(h) / 3).min(256), data, gain: 1.0 })
    }
    /// The grain at a pixel, deviation 1. Neighbouring cells fade over with weights whose squares sum to 1, which keeps
    /// the strength even.
    #[inline]
    fn at(&self, x: usize, y: usize, seed: u32) -> f32 {
        let c = self.cell;
        let (cx, cy) = (x / c, y / c);
        let fade = |t: usize| (std::f32::consts::FRAC_PI_2 * (t as f32 + 0.5) / c as f32).sin_cos();
        let (fx, fy) = (fade(x % c), fade(y % c));
        let mut v = 0.0;
        for (j, wy) in [(0, fy.1), (1, fy.0)] { for (i, wx) in [(0, fx.1), (1, fx.0)] {
            let k = mix(mix(seed, (cx + i) as u32), (cy + j) as u32);
            // each cell reaches one cell to both sides of its corner
            let ox = k as usize % (self.w - 2 * c + 1);
            let oy = hash(k) as usize % (self.h - 2 * c + 1);
            let (px, py) = (ox + x % c + c - i * c, oy + y % c + c - j * c);
            v += wx * wy * self.data[py * self.w + px];
        }}
        v
    }
}

/// How the grain goes on: the settings worked out.
pub struct Look { amp: f32, shadows: f32, mid: f32, highlights: f32, colour: f32, seed: u32, film: Option<&'static Film> }
impl Look {
    pub fn new(s: &Settings, t: &Tile) -> Look {
        let (a, b) = (s.shadows / 100.0, s.highlights / 100.0);
        let film = s.film();
        Look { film, amp: if film.is_some() { s.amount / 50.0 * t.gain } else { s.amount / 100.0 * 0.06 }, shadows: a, mid: 2.0 - (a + b) / 2.0, highlights: b, colour: s.colour / 100.0, seed: s.seed }
    }
    pub fn grain(&self, t: &Tile, x: usize, y: usize) -> [f32; 3] {
        let layer = |k: usize| t.at(x, y, self.seed ^ (0x51ed_0000 + k as u32));
        if let Some(f) = self.film { return if f.mono { [layer(0), 0.0, 0.0] } else { std::array::from_fn(layer) }; }
        let g = t.at(x, y, self.seed);
        if self.colour <= 0.0 { return [g; 3]; }
        let (m, c) = ((1.0 - self.colour).sqrt(), self.colour.sqrt());
        std::array::from_fn(|k| m * g + c * layer(k))
    }
    /// `p`: encoded values 0..1.
    #[inline]
    pub fn put(&self, p: [f32; 3], g: [f32; 3]) -> [f32; 3] {
        let l = (0.3 * p[0] + 0.59 * p[1] + 0.11 * p[2]).clamp(0.0, 1.0);
        if let Some(f) = self.film {
            let at = l * (f.tone.len() - 1) as f32;
            let i = (at as usize).min(f.tone.len() - 2);
            let (a, b, part) = (&f.tone[i], &f.tone[i + 1], at - i as f32);
            // the grain of the three layers, as red, green and blue
            let e: [f32; 3] = std::array::from_fn(|r| (0..3).map(|k| (a[r * 3 + k] + (b[r * 3 + k] - a[r * 3 + k]) * part) * g[k]).sum());
            let grey = 0.2126 * e[0] + 0.7152 * e[1] + 0.0722 * e[2];
            let w = self.amp * (l / 0.03).min(1.0) * ((1.0 - l) / 0.03).min(1.0) * (self.shadows * (1.0 - l).powi(2) + self.mid * 2.0 * l * (1.0 - l) + self.highlights * l * l);
            return std::array::from_fn(|k| (p[k] + w * (grey + self.colour * (e[k] - grey))).clamp(0.0, 1.0));
        }
        let ends = (l / 0.06).min(1.0) * ((1.0 - l) / 0.06).min(1.0);
        let w = self.amp * ends * (self.shadows * (1.0 - l).powi(2) + self.mid * 2.0 * l * (1.0 - l) + self.highlights * l * l);
        std::array::from_fn(|k| (p[k] + w * g[k]).clamp(0.0, 1.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn stats(v: &[f32]) -> (f32, f32) { let n = v.len() as f32; let m = v.iter().sum::<f32>() / n; (m, (v.iter().map(|x| (x - m).powi(2)).sum::<f32>() / n).sqrt()) }
    fn sheet(t: &Tile, n: usize) -> Vec<f32> { (0..n * n).map(|i| t.at(i % n, i / n, 3)).collect() }
    #[test]
    fn even_strength_without_a_grid() {
        let t = Tile::new(&Settings::default(), None, 6000).unwrap();
        let v = sheet(&t, 1536);
        let (m, s) = stats(&v);
        assert!(m.abs() < 0.03 && (s - 1.0).abs() < 0.05, "{m} {s}");
        // as strong in the middle of the cells as where they meet
        let part = |lo: usize| stats(&(0..1536 * 1536).filter(|i| (lo..lo + 32).contains(&(i % 1536 % 256))).map(|i| v[i]).collect::<Vec<_>>()).1;
        assert!((part(0) / part(112) - 1.0).abs() < 0.06, "{} {}", part(0), part(112));
        // and no repeat a tile or a cell away
        for d in [256, 512, 1024] { let c: f32 = (0..500_000).map(|i| v[i] * v[i + d]).sum::<f32>() / 500_000.0; assert!(c.abs() < 0.03, "{d}: {c}"); }
    }
    #[test]
    fn a_scan_loses_its_uneven_light() {
        let n = 700;
        let v: Vec<f32> = (0..n * n).map(|i| 0.3 + 0.4 * (i % n) as f32 / n as f32 + 0.02 * ((hash(i as u32) % 1000) as f32 / 500.0 - 1.0)).collect();
        for size in [0.5, 1.0, 2.5] {
            let t = Tile::new(&Settings { size, ..Default::default() }, Some(&(v.clone(), n)), 6000).unwrap();
            let g = sheet(&t, 1000);
            let half = |r: bool| stats(&(0..1_000_000).filter(|i| (i % 1000 >= 500) == r).map(|i| g[i]).collect::<Vec<_>>());
            assert!((half(false).0 - half(true).0).abs() < 0.05 && (stats(&g).1 - 1.0).abs() < 0.1, "{size}: {:?} {:?}", half(false), half(true));
        }
        assert!(Tile::new(&Settings::default(), Some(&(vec![0.5; n * n], n)), 6000).is_err());
        assert!(Tile::new(&Settings::default(), Some(&(v[..2500].to_vec(), 50)), 6000).is_err());
    }
    #[test]
    fn black_and_white_stay_clean() {
        let t = Tile::new(&Settings::default(), None, 6000).unwrap();
        let l = Look::new(&Settings { amount: 100.0, shadows: 200.0, highlights: 200.0, ..Default::default() }, &t);
        for v in [0.0, 1.0] { assert_eq!(l.put([v; 3], [3.0; 3]), [v; 3]); }
        assert!(l.put([0.5; 3], [1.0; 3])[0] > 0.0);
        let l = Look::new(&Settings { amount: 0.0, ..Default::default() }, &t);
        assert_eq!(l.put([0.4, 0.5, 0.6], [2.0; 3]), [0.4, 0.5, 0.6]);
    }
    #[test]
    fn films_get_the_strength_of_their_data() {
        for name in ["Kodak Tri-X 400", "Kodak Portra 400", "Kodak Vision3 500T 5219"] {
            let f = find(name).unwrap();
            let s = Settings::of_film(f, 5);
            let t = Tile::new(&s, None, 6000).unwrap();
            let l = Look::new(&s, &t);
            let n = 600;
            let px: Vec<[f32; 3]> = (0..n * n).map(|i| l.put([0.5; 3], l.grain(&t, i % n, i / n))).collect();
            // means over 32 × 32 pixels: the crystals no longer matter, only the granularity
            let mut blocks = Vec::new();
            for by in 0..n / 32 { for bx in 0..n / 32 { blocks.push((0..1024).map(|i| px[(by * 32 + i / 32) * n + bx * 32 + i % 32][1]).sum::<f32>() / 1024.0); } }
            let want = (0..3).map(|k| f.tone[16][3 + k].powi(2)).sum::<f32>().sqrt() * (6000.0 / f.width / 100.0) / 32.0;
            let got = stats(&blocks).1;
            assert!((got / want - 1.0).abs() < 0.25, "{name}: {got} {want}");
            assert!((stats(&px.iter().map(|p| p[1]).collect::<Vec<_>>()).0 - 0.5).abs() < 0.004, "{name}");
            // without colour it is grey, and as strong in brightness
            let grey = Look::new(&Settings { colour: 0.0, ..s.clone() }, &t).put([0.5; 3], l.grain(&t, 9, 9));
            assert!((grey[0] - grey[2]).abs() < 1e-6);
        }
    }
}
