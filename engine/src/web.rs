use crate::{color, cube::Cube, fit, library, model};
use wasm_bindgen::prelude::*;

fn err(e: &str) -> JsValue { JsValue::from_str(e) }
fn half(v: f32) -> u16 {
    let b = v.clamp(0.0, 1.0).to_bits();
    let e = (b >> 23) as i32 - 112;
    if e <= 0 { return if e < -10 { 0 } else { (((b & 0x7f_ffff) | 0x80_0000) >> (14 - e)) as u16 }; }
    ((e as u16) << 10) + ((b >> 13) & 0x3ff) as u16 + ((b >> 12) & 1) as u16
}
/// `f` over an n³ grid (red fastest) as RGBA half floats: a 3D texture.
fn bake(n: usize, f: impl Fn([f32; 3]) -> [f32; 3]) -> Vec<u16> {
    let k = |i: usize| i as f32 / (n - 1) as f32;
    let mut v = Vec::with_capacity(n * n * n * 4);
    for b in 0..n { for g in 0..n { for r in 0..n {
        let o = f([k(r), k(g), k(b)]);
        v.extend([half(o[0]), half(o[1]), half(o[2]), 0x3c00]);
    }}}
    v
}
fn stages(settings: &str) -> Result<model::Stages, JsValue> {
    // (a preset names some settings only; the rest are the defaults)
    let s = serde_json::from_str(settings).map_err(|e| err(&e.to_string()))?;
    Ok(model::Stages::new(&s))
}

/// The preset, evaluated by LightCraft's colour stages, as a 3D texture for the GPU.
#[wasm_bindgen]
pub fn bake_preset(settings: &str, n: usize) -> Result<Vec<u16>, JsValue> {
    let st = stages(settings)?;
    Ok(bake(n, |c| st.fast(model::to_working(c)).map(model::encode)))
}

#[wasm_bindgen]
pub struct Lut { cube: Cube }
#[wasm_bindgen]
impl Lut {
    pub fn cube(text: &str) -> Result<Lut, JsValue> { Cube::parse(text).map(|cube| Lut { cube }).map_err(|e| err(&e)) }
    /// A library file, gunzipped.
    pub fn library(raw: &[u8]) -> Result<Lut, JsValue> { library::decode(raw).map(|cube| Lut { cube }).ok_or_else(|| err("library")) }
    /// The same LUT with true skin.
    pub fn keep_skin(&mut self) { self.cube = crate::skin::protect(&self.cube); }
    /// The same LUT with the corrections built in (`adjust::Adjust` as JSON).
    pub fn adjust(&mut self, a: &str) -> Result<(), JsValue> {
        self.cube = crate::adjust::Adjust::parse(a).map_err(|e| err(&e.to_string()))?.apply(&self.cube);
        Ok(())
    }
    /// A LUT for Cineon log, made to fit finished pictures.
    pub fn cineon(&mut self) -> Result<(), JsValue> { self.cube = crate::cineon::finished(&self.cube).ok_or_else(|| err("cineon"))?; Ok(()) }
    /// A HaldCLUT picture (RGBA, side × side).
    pub fn hald(rgba: &[u8], side: usize) -> Result<Lut, JsValue> {
        let level = (2..=16usize).find(|l| l * l * l == side).filter(|_| rgba.len() == side * side * 4).ok_or_else(|| err("hald"))?;
        let n = level * level;
        let full = Cube { title: String::new(), size: n, min: [0.0; 3], max: [1.0; 3], one_d: false, skin: false,
            data: rgba.chunks_exact(4).map(|p| [p[0], p[1], p[2]].map(|v| f32::from(v) / 255.0)).collect() };
        if n <= 64 { return Ok(Lut { cube: full }); }
        let at = |i: usize| i as f32 / 47.0;
        let data = (0..48 * 48 * 48).map(|i| full.apply([at(i % 48), at(i / 48 % 48), at(i / 48 / 48)])).collect();
        Ok(Lut { cube: Cube { size: 48, data, ..full } })
    }
    pub fn bake(&self, n: usize) -> Vec<u16> { bake(n, |c| self.cube.apply(c)) }
    /// Whether the LUT looks made for log footage: black well above input 0 and white far below input 1.
    pub fn log(&self) -> bool {
        let l = |x: f32| color::lab(self.cube.apply([x; 3]))[0];
        l(0.1) < 2.5 && l(0.65) > 93.0
    }
    /// The LUT as a `.cube` file.
    pub fn text(&self, title: &str) -> String {
        use std::fmt::Write;
        let c = &self.cube;
        let mut s = format!("TITLE \"{}\"\n{} {}\n", title.replace(['"', '\n', '\r'], " "), if c.one_d { "LUT_1D_SIZE" } else { "LUT_3D_SIZE" }, c.size);
        let _ = write!(s, "DOMAIN_MIN {} {} {}\nDOMAIN_MAX {} {} {}\n", c.min[0], c.min[1], c.min[2], c.max[0], c.max[1], c.max[2]);
        for d in &c.data { let _ = writeln!(s, "{:.6} {:.6} {:.6}", d[0], d[1], d[2]); }
        s
    }
    /// Fits settings to the LUT; `photo` is 8-bit RGB (may be empty). `progress(0..1)`.
    pub fn fit(&self, photo: &[u8], progress: &js_sys::Function) -> String {
        let mut cb = |f: f32| { let _ = progress.call1(&JsValue::NULL, &JsValue::from_f64(f64::from(f))); };
        let s = fit::fit(&self.cube, 6, photo, &mut cb).p.settings();
        let v = serde_json::to_value(&s).unwrap_or_default();
        let pick = |k: &str| v[k].clone();
        serde_json::json!({"match": fit::typical_score(&self.cube, &s).within2, "settings": {"process": pick("process"), "treatment": "color", "curve": pick("curve"),
            "color": pick("color"), "mixer": pick("mixer"), "point_colors": pick("point_colors"), "grading": pick("grading")}}).to_string()
    }
    /// The share (%) of an RGB picture's pixels where the preset is within ΔE2000 2 of the LUT.
    pub fn score(&self, settings: &str, rgb: &[u8]) -> Result<f64, JsValue> {
        let st = stages(settings)?;
        let n = rgb.len() / 3;
        let ok = rgb.chunks_exact(3).filter(|p| {
            let c = [p[0], p[1], p[2]].map(|v| f32::from(v) / 255.0);
            color::de2000(color::lab_lin(st.fast(model::to_working(c))), color::lab(self.cube.apply(c))) <= 2.0
        }).count();
        Ok(100.0 * ok as f64 / n.max(1) as f64)
    }
}
