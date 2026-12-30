//! Corrections that go with every look: exposure and white balance, on the photo before it.
//! In a preset they are LightCraft's Exposure, Channel Mixer (input gains); here they go into a LUT.
use crate::{color, cube::Cube, model};
use lightcraft_pipeline::finish::{EXPOSURE_KNEE, exposure_scale};

#[derive(Clone, Copy, Debug, Default)]
pub struct Adjust {
    /// stops
    pub ev: f32,
    /// −100..100: cooler..warmer, greener..more magenta
    pub temp: f32,
    pub tint: f32,
}

/// Gains on linear Rec.2020 that keep the brightness of grey.
pub fn gains(temp: f32, tint: f32) -> [f32; 3] {
    let g = [(temp * 0.004).exp2(), (-tint * 0.003).exp2(), (-temp * 0.007).exp2()];
    let y = 0.2627 * g[0] + 0.678 * g[1] + 0.0593 * g[2];
    g.map(|v| v / y)
}

impl Adjust {
    pub fn parse(text: &str) -> Result<Adjust, serde_json::Error> {
        let v: serde_json::Value = serde_json::from_str(text)?;
        let n = |k: &str| v[k].as_f64().unwrap_or(0.0) as f32;
        Ok(Adjust { ev: n("ev"), temp: n("temp"), tint: n("tint") })
    }
    pub fn before(&self, rgb: [f32; 3]) -> [f32; 3] {
        let gain = self.ev.exp2();
        let w = model::to_working(rgb).map(|v| v * gain);
        let k = exposure_scale(w, gain, EXPOSURE_KNEE);
        let g = gains(self.temp, self.tint);
        let w: [f32; 3] = std::array::from_fn(|c| w[c] * k * g[c]);
        let m = model::from_working();
        std::array::from_fn(|i| color::enc((m[i][0] * w[0] + m[i][1] * w[1] + m[i][2] * w[2]).clamp(0.0, 1.0)))
    }
    pub fn apply(&self, cube: &Cube) -> Cube {
        let n = if cube.one_d { 49 } else { cube.size.clamp(49, 65) };
        let at = |i: usize| i as f32 / (n - 1) as f32;
        let data = (0..n * n * n).map(|i| cube.apply(self.before([at(i % n), at(i / n % n), at(i / n / n)]))).collect();
        Cube { title: cube.title.clone(), size: n, min: [0.0; 3], max: [1.0; 3], data, one_d: false, skin: cube.skin }
    }
}
