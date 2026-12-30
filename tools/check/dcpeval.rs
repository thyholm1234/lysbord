use lightcraft_raw::{color::*, dcp::parse_dcp, profile::ProfileTables};
use std::io::BufRead;
fn main() {
    let p = parse_dcp(&std::fs::read(std::env::args().nth(1).unwrap()).unwrap()).unwrap();
    eprintln!("{} | {}", p.name, p.camera_model);
    let v: Vec<Vec<f64>> = std::io::stdin().lock().lines().map(|l| l.unwrap().split_whitespace().map(|x| x.parse().unwrap()).collect()).collect();
    let n = [v[0][0], v[0][1], v[0][2]];                   // first line: the camera's neutral
    let xy = neutral_to_xy(&p.color, n); let t = camera_transform_of(&p.color, xy);
    let tab = ProfileTables::new(&p.color.profile, illuminant_weight(&p.color, xy)); let m = t.matrix.to_f32();
    println!("{} {}", xy.x, xy.y);
    for c in &v[1..] {
        let w: [f32; 3] = std::array::from_fn(|i| (c[i] / n[i]) as f32); let _ = t.wb;
        let r: [f32; 3] = std::array::from_fn(|i| (0..3).map(|j| m[i][j] * w[j]).sum()); let r = tab.as_ref().map_or(r, |t| t.apply(r, 1.0));
        println!("{} {} {}", r[0], r[1], r[2]);
    }
}
