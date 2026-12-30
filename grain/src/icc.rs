//! Enough of a colour profile to show the picture right on an sRGB screen: matrix profiles, as LightCraft writes them.
fn u32_at(b: &[u8], i: usize) -> Option<usize> { Some(u32::from_be_bytes(b.get(i..i + 4)?.try_into().ok()?) as usize) }
fn fixed(b: &[u8], i: usize) -> Option<f32> { Some(i32::from_be_bytes(b.get(i..i + 4)?.try_into().ok()?) as f32 / 65536.0) }
fn tag<'a>(b: &'a [u8], name: &[u8; 4]) -> Option<&'a [u8]> {
    (0..u32_at(b, 128)?.min(100)).find_map(|i| { let e = 132 + 12 * i; (b.get(e..e + 4)? == name).then(|| b.get(u32_at(b, e + 4)?..))? })
}
fn curve(t: &[u8], x: f32) -> Option<f32> {
    if t.starts_with(b"curv") {
        let n = u32_at(t, 8)?;
        let at = |i: usize| t.get(12 + 2 * i..14 + 2 * i).map(|v| f32::from(u16::from_be_bytes([v[0], v[1]])));
        return Some(match n { 0 => x, 1 => x.powf(at(0)? / 256.0), _ => { let p = x * (n - 1) as f32; let i = (p as usize).min(n - 2); (at(i)? + (at(i + 1)? - at(i)?) * (p - i as f32)) / 65535.0 } });
    }
    if !t.starts_with(b"para") { return None; }
    let kind = *t.get(9)?;
    let p = |i: usize| fixed(t, 12 + 4 * i);
    let g = p(0)?;
    if kind == 0 { return Some(x.powf(g)); }
    let (a, b) = (p(1)?, p(2)?);
    let (c, d, e, f) = match kind { 1 => (0.0, -b / a, 0.0, 0.0), 2 => (0.0, -b / a, p(3)?, p(3)?), 3 => (p(3)?, p(4)?, 0.0, 0.0), _ => (p(3)?, p(4)?, p(5)?, p(6)?) };
    Some(if x >= d { (a * x + b).max(0.0).powf(g) + e } else { c * x + f })
}
/// From encoded picture values to sRGB.
pub struct ToScreen { lin: Vec<f32>, m: [[f32; 3]; 3], plain: bool }
impl ToScreen {
    pub fn new(icc: Option<&[u8]>) -> ToScreen {
        let made = icc.and_then(|b| {
            let x: Vec<[f32; 3]> = [b"rXYZ", b"gXYZ", b"bXYZ"].iter().map(|n| { let t = tag(b, n)?; Some([fixed(t, 8)?, fixed(t, 12)?, fixed(t, 16)?]) }).collect::<Option<_>>()?;
            let trc = tag(b, b"rTRC")?;
            let lin = (0..1024).map(|i| curve(trc, i as f32 / 1023.0)).collect::<Option<Vec<_>>>()?;
            const D50: [[f32; 3]; 3] = [[3.1341, -1.6174, -0.4907], [-0.9788, 1.9161, 0.0335], [0.0719, -0.2290, 1.4054]];
            Some(ToScreen { lin, m: std::array::from_fn(|r| std::array::from_fn(|c| (0..3).map(|k| D50[r][k] * x[c][k]).sum())), plain: false })
        });
        made.unwrap_or(ToScreen { lin: vec![], m: [[0.0; 3]; 3], plain: true })
    }
    pub fn show(&self, p: [f32; 3]) -> [u8; 3] {
        if self.plain { return p.map(|v| (v * 255.0 + 0.5) as u8); }
        let l = p.map(|v| self.lin[(v.clamp(0.0, 1.0) * 1023.0 + 0.5) as usize]);
        self.m.map(|r| { let v = (r[0] * l[0] + r[1] * l[1] + r[2] * l[2]).clamp(0.0, 1.0); ((if v <= 0.003_130_8 { 12.92 * v } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 }) * 255.0 + 0.5) as u8 })
    }
}
#[cfg(test)]
mod tests {
    #[test]
    fn broken_profiles_are_left_alone() {
        for b in [&b""[..], &[0; 140], &[255; 400]] { assert_eq!(super::ToScreen::new(Some(b)).show([1.0, 0.0, 0.5]), [255, 0, 128]); }
    }
}
