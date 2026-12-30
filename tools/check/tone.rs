//! LightCraft's RAW curves at scene light 2^-10 to 2^3 (quarter stops), for RAW_CURVE and SOFT_CURVE in web/js/gpu.js.
//! Put it in crates/pipeline/examples of a LightCraft checkout: cargo run --release -p lightcraft-pipeline --example tone, with the 32 points of library/soft_curve.py on stdin
use lightcraft_pipeline::{SourceInfo, finish::base_tone, tone::CameraTone};
fn main() {
    let k: Vec<f32> = std::io::read_to_string(std::io::stdin()).unwrap().split_whitespace().map(|v| v.parse().unwrap()).collect();
    let soft = CameraTone::new(std::array::from_fn(|i| [k[2 * i], k[2 * i + 1]]));
    for info in [SourceInfo { raw: true, ..Default::default() }, SourceInfo { raw: true, camera_tone: soft, camera_tone_rgb: true, ..Default::default() }] {
        let t = base_tone(&Default::default(), &info, 1.0);
        println!("{}", (0..=52).map(|i| format!("{:.5}", t.apply((-10.0 + i as f32 * 0.25).exp2())).trim_start_matches('0').to_string()).collect::<Vec<_>>().join(","));
    }
}
