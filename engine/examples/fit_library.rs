//! Fits a LightCraft preset to every LUT of the film library: `cargo run --release --example fit_library -- ../web/library`
use lysbord_engine::{fit, library, model};
use rayon::prelude::*;
fn gunzip(b: &[u8]) -> Vec<u8> { miniz_oxide::inflate::decompress_to_vec(&b[10..b.len() - 8]).expect("gzip without optional fields") }
fn main() {
    let dir = std::path::PathBuf::from(std::env::args().nth(1).expect("library folder"));
    let cache = dir.join("../../engine/target/fits");
    std::fs::create_dir_all(&cache).unwrap();
    let looks: Vec<serde_json::Value> = serde_json::from_slice(&std::fs::read(dir.join("looks.json")).unwrap()).unwrap();
    let done = std::sync::atomic::AtomicUsize::new(0);
    let r2 = |v: f32| (f64::from(v) * 100.0).round() / 100.0;
    let fits: Vec<(String, serde_json::Value)> = looks.par_iter().with_max_len(1).map(|l| {
        let id = l["id"].as_str().unwrap().to_string();
        let file = cache.join(format!("{id}.json"));
        if let Ok(b) = std::fs::read(&file) { return (id, serde_json::from_slice(&b).unwrap()); }
        let cube = library::decode(&gunzip(&std::fs::read(dir.join(format!("luts/{id}.bin.gz"))).unwrap())).unwrap();
        let run = |grid| { let o = fit::fit(&cube, grid, &[], &mut |_| {}); let s = o.p.settings(); let t = fit::typical_score(&cube, &s); (o, s, t) };
        let (mut o, mut s, mut t) = run(6);
        // a poor result can be a dead end: start over on other colours and keep the better one
        if t.within2 < 90.0 { let b = run(7); if b.2.within2 > t.within2 { (o, s, t) = b; } }
        let mut v = serde_json::to_value(&s).unwrap();
        round(&mut v);
        let pick = |k: &str| v[k].clone();
        let out = serde_json::json!({"match": r2(t.within2), "mean": r2(t.mean), "all": r2(o.cube.within2), "settings": {"process": pick("process"), "treatment": "color", "curve": pick("curve"),
            "color": pick("color"), "mixer": pick("mixer"), "point_colors": pick("point_colors"), "grading": pick("grading")}});
        std::fs::write(&file, out.to_string()).unwrap();
        eprintln!("{:3}/{} {id}: {:.1} %  (all colours {:.1} %)", done.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1, looks.len(), t.within2, o.cube.within2);
        (id, out)
    }).collect();
    let map: serde_json::Map<String, serde_json::Value> = fits.into_iter().collect();
    std::fs::write(dir.join("presets.json"), serde_json::Value::Object(map).to_string()).unwrap();
    let _ = model::PTS;
}
fn round(v: &mut serde_json::Value) {
    match v {
        serde_json::Value::Number(n) => if let Some(f) = n.as_f64() && n.is_f64() { *v = serde_json::json!((f * 1e4).round() / 1e4); },
        serde_json::Value::Array(a) => a.iter_mut().for_each(round),
        serde_json::Value::Object(o) => o.values_mut().for_each(round),
        _ => {}
    }
}
