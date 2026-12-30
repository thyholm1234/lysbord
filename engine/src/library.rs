//! The film library's LUT files: gzip of planar u16 (low bytes, then high bytes), delta coded along red.
use crate::cube::Cube;

pub const N: usize = 33;

/// `raw`: the file, already gunzipped.
pub fn decode(raw: &[u8]) -> Option<Cube> {
    let n = N * N * N * 3;
    if raw.len() != n * 2 { return None; }
    let mut data = vec![[0.0f32; 3]; N * N * N];
    for ch in 0..3 {
        for row in 0..N * N {
            let mut v = 0u16;
            for r in 0..N {
                let i = ch * N * N * N + row * N + r;
                v = v.wrapping_add(u16::from(raw[i]) | u16::from(raw[n + i]) << 8);
                data[row * N + r][ch] = f32::from(v) / 65535.0;
            }
        }
    }
    Some(Cube { title: String::new(), size: N, min: [0.0; 3], max: [1.0; 3], data, one_d: false, skin: false })
}
