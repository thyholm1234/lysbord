//! A RAW file through LightCraft: decode, camera profile, white balance as shot, base tone. The neutral picture the
//! film looks go on top of.
use lightcraft_develop::DevelopSettings;
use lightcraft_engine::files::load_bytes_with;
use lightcraft_pipeline::{RenderRequest, render};

pub struct Picture { pub width: usize, pub height: usize, pub rgba: Vec<u8> }

/// `UniqueCameraModel`-like name of the camera that took the file ("SONY ILCE-7M4"), empty when unknown.
pub fn camera(bytes: &[u8]) -> String {
    let m = lightcraft_meta::extract(bytes);
    let (make, model) = (m.make.unwrap_or_default(), m.model.unwrap_or_default());
    if model.to_lowercase().starts_with(&make.to_lowercase()) { model } else { format!("{make} {model}") }.trim().to_string()
}

/// Develops `bytes` no larger than `edge`, with `settings` (JSON, the rest are defaults) with the camera profile `dcp` in place of the file's own colour.
pub fn develop(bytes: &[u8], dcp: Option<&[u8]>, edge: usize, settings: &str) -> Result<Picture, String> {
    let profile = dcp.map(lightcraft_raw::dcp::parse_dcp).transpose().map_err(|e| e.to_string())?;
    let (img, info) = load_bytes_with(bytes, edge, profile.as_ref())?;
    let s: DevelopSettings = serde_json::from_str(settings).map_err(|e| e.to_string())?;
    let r = render(&img, &info, &s, &RenderRequest::fit(edge, edge)).image;
    let mut rgba = Vec::with_capacity(r.width * r.height * 4);
    for y in 0..r.height { for x in 0..r.width { let p = r.get(x, y); rgba.extend_from_slice(&[p[0], p[1], p[2], 255]); } }
    Ok(Picture { width: r.width, height: r.height, rgba })
}

#[cfg(target_arch = "wasm32")]
mod web {
    use wasm_bindgen::prelude::*;
    #[wasm_bindgen]
    pub struct Developed { w: usize, h: usize, rgba: Vec<u8> }
    #[wasm_bindgen]
    impl Developed {
        #[wasm_bindgen(getter)]
        pub fn width(&self) -> usize { self.w }
        #[wasm_bindgen(getter)]
        pub fn height(&self) -> usize { self.h }
        pub fn take(&mut self) -> Vec<u8> { std::mem::take(&mut self.rgba) }
    }
    #[wasm_bindgen]
    pub fn camera(bytes: &[u8]) -> String { super::camera(bytes) }
    #[wasm_bindgen]
    pub fn develop(bytes: &[u8], dcp: Option<Vec<u8>>, edge: usize, settings: &str) -> Result<Developed, JsValue> {
        super::develop(bytes, dcp.as_deref(), edge, settings).map(|p| Developed { w: p.width, h: p.height, rgba: p.rgba }).map_err(|e| JsValue::from_str(&e))
    }
}
