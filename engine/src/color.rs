//! CIE Lab of encoded sRGB, and CIEDE2000.
pub fn dec(v: f32) -> f32 {
    if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
}
pub fn enc(v: f32) -> f32 {
    if v <= 0.0031308 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 }
}
pub fn lab_lin(c: [f32; 3]) -> [f32; 3] {
    let x = (0.4124564 * c[0] + 0.3575761 * c[1] + 0.1804375 * c[2]) / 0.95047;
    let y = 0.2126729 * c[0] + 0.7151522 * c[1] + 0.0721750 * c[2];
    let z = (0.0193339 * c[0] + 0.1191920 * c[1] + 0.9503041 * c[2]) / 1.08883;
    let f = |t: f32| if t > 0.008856452 { t.cbrt() } else { t * 7.787037 + 16.0 / 116.0 };
    let (fx, fy, fz) = (f(x), f(y), f(z));
    [116.0 * fy - 16.0, 500.0 * (fx - fy), 200.0 * (fy - fz)]
}
pub fn lab(e: [f32; 3]) -> [f32; 3] {
    lab_lin(e.map(dec))
}
pub fn de2000(p: [f32; 3], q: [f32; 3]) -> f32 {
    let (l1, a1, b1, l2, a2, b2) = (p[0] as f64, p[1] as f64, p[2] as f64, q[0] as f64, q[1] as f64, q[2] as f64);
    let c = (a1.hypot(b1) + a2.hypot(b2)) / 2.0;
    let g = 0.5 * (1.0 - (c.powi(7) / (c.powi(7) + 6103515625.0)).sqrt());
    let (a1, a2) = (a1 * (1.0 + g), a2 * (1.0 + g));
    let (c1, c2) = (a1.hypot(b1), a2.hypot(b2));
    let h = |a: f64, b: f64| if a == 0.0 && b == 0.0 { 0.0 } else { b.atan2(a).to_degrees().rem_euclid(360.0) };
    let (h1, h2) = (h(a1, b1), h(a2, b2));
    let mut dh = h2 - h1;
    if c1 * c2 == 0.0 { dh = 0.0 } else if dh > 180.0 { dh -= 360.0 } else if dh < -180.0 { dh += 360.0 }
    let dhh = 2.0 * (c1 * c2).sqrt() * (dh.to_radians() / 2.0).sin();
    let (dl, dc, lm, cm) = (l2 - l1, c2 - c1, (l1 + l2) / 2.0, (c1 + c2) / 2.0);
    let hm = if c1 * c2 == 0.0 { h1 + h2 } else if (h1 - h2).abs() <= 180.0 { (h1 + h2) / 2.0 } else if h1 + h2 < 360.0 { (h1 + h2 + 360.0) / 2.0 } else { (h1 + h2 - 360.0) / 2.0 };
    let r = |d: f64| d.to_radians().cos();
    let t = 1.0 - 0.17 * r(hm - 30.0) + 0.24 * r(2.0 * hm) + 0.32 * r(3.0 * hm + 6.0) - 0.20 * r(4.0 * hm - 63.0);
    let sl = 1.0 + 0.015 * (lm - 50.0).powi(2) / (20.0 + (lm - 50.0).powi(2)).sqrt();
    let (sc, sh) = (1.0 + 0.045 * cm, 1.0 + 0.015 * cm * t);
    let rt = -(60.0 * (-((hm - 275.0) / 25.0).powi(2)).exp()).to_radians().sin() * 2.0 * (cm.powi(7) / (cm.powi(7) + 6103515625.0)).sqrt();
    ((dl / sl).powi(2) + (dc / sc).powi(2) + (dhh / sh).powi(2) + rt * (dc / sc) * (dhh / sh)).max(0.0).sqrt() as f32
}
