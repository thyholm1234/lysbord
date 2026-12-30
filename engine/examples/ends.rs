//! How each preset treats the greys near white and black, next to its LUT: `cargo run --release --example ends`
use lysbord_engine::{color, library, model};
fn gunzip(b: &[u8]) -> Vec<u8> { miniz_oxide::inflate::decompress_to_vec(&b[10..b.len() - 8]).unwrap() }
fn main() {
    let p: serde_json::Map<String, serde_json::Value> = serde_json::from_slice(&std::fs::read("../web/library/presets.json").unwrap()).unwrap();
    let (mut hi, mut lo, mut bad) = (vec![], vec![], vec![]);
    let mut drop = vec![];
    for (id, v) in &p {
        let cube = library::decode(&gunzip(&std::fs::read(format!("../web/library/luts/{id}.bin.gz")).unwrap())).unwrap();
        let st = model::Stages::new(&serde_json::from_value(v["settings"].clone()).unwrap());
        let e = |g: f32| color::de2000(color::lab_lin(st.all(model::to_working([g; 3]))), color::lab(cube.apply([g; 3])));
        let h = (0..=12).map(|i| e(0.88 + 0.01 * i as f32)).fold(0.0, f32::max);
        let l = (0..=12).map(|i| e(0.01 * i as f32)).fold(0.0, f32::max);
        let mut top = -1.0f32; let mut d = 0.0f32;
        for i in 0..=255 { let y = color::lab_lin(st.all(model::to_working([i as f32 / 255.0; 3])))[0]; d = d.max(top - y); top = top.max(y); }
        if h > 2.0 || l > 2.0 || d > 0.5 { bad.push(format!("{id} hvid {h:.1} sort {l:.1} fald {d:.1}")); }
        hi.push(h); lo.push(l); drop.push(d);
    }
    for (n, v) in [("hvid", &mut hi), ("sort", &mut lo), ("fald i L", &mut drop)] { v.sort_by(f32::total_cmp); println!("{n}: median {:.2} p95 {:.2} max {:.2}", v[v.len() / 2], v[v.len() * 95 / 100], v[v.len() - 1]); }
    println!("{} af {} uden for: {:?}", bad.len(), p.len(), bad);
}
