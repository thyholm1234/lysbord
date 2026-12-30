//! Fits a LightCraft preset to every LUT of the film library: `cargo run --release --example fit_library -- ../web/library`
//! REFIT=1 looks for better presets for every look (about 40 minutes on 20 threads), REFIT="<id> <id>.skin" for some.
use lysbord_engine::{fit, library};
use rayon::prelude::*;
fn gunzip(b: &[u8]) -> Vec<u8> { miniz_oxide::inflate::decompress_to_vec(&b[10..b.len() - 8]).expect("gzip without optional fields") }
fn main() {
    let refit = std::env::var("REFIT").unwrap_or_default();
    let dir = std::path::PathBuf::from(std::env::args().nth(1).expect("library folder"));
    let cache = dir.join("../../engine/fits");
    std::fs::create_dir_all(&cache).unwrap();
    let looks: Vec<serde_json::Value> = serde_json::from_slice(&std::fs::read(dir.join("looks.json")).unwrap()).unwrap();
    for skin in [false, true] { pass(&dir, &cache, &looks, skin, &refit); }
}
/// Every look, or every colour look with true skin (ids stay the same, in a file of their own).
fn pass(dir: &std::path::Path, cache: &std::path::Path, looks: &[serde_json::Value], skin: bool, refit: &str) {
    let done = std::sync::atomic::AtomicUsize::new(0);
    let r2 = |v: f32| (f64::from(v) * 100.0).round() / 100.0;
    let fits: Vec<(String, serde_json::Value)> = looks.par_iter().with_max_len(1).filter(|l| !skin || l["kind"] != "bw").map(|l| {
        let id = l["id"].as_str().unwrap().to_string();
        let file = cache.join(format!("{id}{}.json", if skin { ".skin" } else { "" }));
        let old: Option<serde_json::Value> = std::fs::read(&file).ok().map(|b| serde_json::from_slice(&b).unwrap());
        let again = refit == "1" || refit.split_whitespace().any(|x| file.file_stem().is_some_and(|n| n == x));
        if let Some(o) = &old && !again { return (id, o.clone()); }
        let mut cube = library::decode(&gunzip(&std::fs::read(dir.join(format!("luts/{id}.bin.gz"))).unwrap())).unwrap();
        if skin { cube = lysbord_engine::skin::protect(&cube); }
        // the search can end in a dead end, so start it in three ways and keep the best (REFIT: also the one there was)
        let mut found: Vec<_> = [(6, 6.0), (6, 20.0), (7, 20.0)].into_par_iter().map(|(grid, ends)| fit::fit(&cube, grid, ends, &[], &mut |_| {}).p.settings()).collect();
        found.extend(old.and_then(|o| serde_json::from_value(o["settings"].clone()).ok()));
        // judged as saved, and also rounded harder: a Point Color on the edge of a colour can fall apart from the fourth decimal
        let saved = |s: &lightcraft_develop::DevelopSettings, k: f64| { let mut v = serde_json::to_value(s).unwrap(); round(&mut v, k); v };
        let back = |v: &serde_json::Value| serde_json::from_value::<lightcraft_develop::DevelopSettings>(v.clone()).unwrap();
        let worst = |s: &lightcraft_develop::DevelopSettings| [1e4, 1e6].map(|k| fit::rank(&cube, &back(&saved(s, k)))).into_iter().fold(0.0, f32::max);
        let s = found.into_iter().map(|s| (worst(&s), s)).min_by(|a, b| a.0.total_cmp(&b.0)).unwrap().1;
        let v = saved(&s, 1e6);
        let s = back(&v);
        let t = fit::typical_score(&cube, &s);
        let pick = |k: &str| v[k].clone();
        let mut out = serde_json::json!({"match": r2(t.within2), "mean": r2(t.mean), "settings": {"process": pick("process"), "treatment": "color", "curve": pick("curve"),
            "color": pick("color"), "mixer": pick("mixer"), "point_colors": pick("point_colors"), "grading": pick("grading")}});
        if skin { out["skin"] = serde_json::json!(r2(fit::skin_score(&cube, &s).mean)); }
        std::fs::write(&file, out.to_string()).unwrap();
        eprintln!("{:3}/{} {id}{}: {:.1} %", done.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1, looks.len(), if skin { " skin" } else { "" }, t.within2);
        (id, out)
    }).collect();
    let map: serde_json::Map<String, serde_json::Value> = fits.into_iter().collect();
    std::fs::write(dir.join(if skin { "presets-skin.json" } else { "presets.json" }), serde_json::Value::Object(map).to_string()).unwrap();
}
fn round(v: &mut serde_json::Value, k: f64) {
    match v {
        serde_json::Value::Number(n) => if let Some(f) = n.as_f64() && n.is_f64() { *v = serde_json::json!((f * k).round() / k); },
        serde_json::Value::Array(a) => a.iter_mut().for_each(|x| round(x, k)),
        serde_json::Value::Object(o) => o.values_mut().for_each(|x| round(x, k)),
        _ => {}
    }
}
