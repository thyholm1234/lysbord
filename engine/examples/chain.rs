//! Greys from scene light through LightCraft's default RAW curve, with and without a camera offset.
use lightcraft_pipeline::default_tone;
fn main() {
    for i in 0..=120 { let ev = -9.0 + i as f32 * 0.1; let v = 0.18 * ev.exp2(); let y = default_tone::curve(0.0).unwrap().apply(v); println!("{ev:.2} {v:.6} {y:.6}"); }
    for (a, b) in [("SONY", "ILCE-7M4"), ("NIKON CORPORATION", "NIKON Z f"), ("Canon", "Canon EOS R5"), ("SONY", "ILCE-7M3")] { eprintln!("{b}: {}", default_tone::camera_ev(a, b)); }
}
