//! `.cube` files (3D, and 1D as a shaper-less LUT).
#[derive(Clone, Debug)]
pub struct Cube {
    pub title: String,
    pub size: usize,
    pub min: [f32; 3],
    pub max: [f32; 3],
    pub data: Vec<[f32; 3]>,
    pub one_d: bool,
    /// true skin: see `skin`
    pub skin: bool,
}

impl Cube {
    pub fn parse(text: &str) -> Result<Cube, String> {
        let mut c = Cube { title: String::new(), size: 0, min: [0.0; 3], max: [1.0; 3], data: Vec::new(), one_d: false, skin: false };
        let three = |s: &str| -> Option<[f32; 3]> {
            let v: Vec<f32> = s.split_whitespace().take(3).filter_map(|x| x.parse().ok()).collect();
            (v.len() == 3 && v.iter().all(|x| x.is_finite())).then(|| [v[0], v[1], v[2]])
        };
        for line in text.trim_start_matches('\u{feff}').lines() {
            let l = line.trim();
            if l.is_empty() || l.starts_with('#') {
                continue;
            }
            let (key, rest) = l.split_once(char::is_whitespace).unwrap_or((l, ""));
            match key {
                "TITLE" => c.title = rest.trim().trim_matches('"').to_string(),
                "LUT_3D_SIZE" | "LUT_1D_SIZE" => {
                    if c.size != 0 {
                        return Err("combined".into());
                    }
                    c.one_d = key == "LUT_1D_SIZE";
                    c.size = rest.trim().parse().map_err(|_| "size".to_string())?;
                    let top = if c.one_d { 65536 } else { 129 };
                    if c.size < 2 || c.size > top {
                        return Err("size".into());
                    }
                }
                "DOMAIN_MIN" => c.min = three(rest).ok_or("domain")?,
                "DOMAIN_MAX" => c.max = three(rest).ok_or("domain")?,
                "LUT_3D_INPUT_RANGE" | "LUT_1D_INPUT_RANGE" => {
                    let v: Vec<f32> = rest.split_whitespace().filter_map(|x| x.parse().ok()).collect();
                    if v.len() == 2 {
                        c.min = [v[0]; 3];
                        c.max = [v[1]; 3];
                    }
                }
                _ => {
                    if key.starts_with(|ch: char| ch.is_ascii_digit() || ch == '-' || ch == '.' || ch == '+') {
                        c.data.push(three(l).ok_or("row")?);
                    }
                }
            }
        }
        let want = if c.one_d { c.size } else { c.size.pow(3) };
        if c.size == 0 {
            return Err("nosize".into());
        }
        if c.data.len() != want {
            return Err(format!("count {} {}", c.data.len(), want));
        }
        if (0..3).any(|k| c.max[k] <= c.min[k]) {
            return Err("domain".into());
        }
        Ok(c)
    }

    /// Tetrahedral interpolation, as LightCraft applies a `.cube`.
    pub fn apply(&self, rgb: [f32; 3]) -> [f32; 3] {
        let n = self.size;
        let p: [f32; 3] = std::array::from_fn(|k| ((rgb[k] - self.min[k]) / (self.max[k] - self.min[k])).clamp(0.0, 1.0) * (n - 1) as f32);
        let i: [usize; 3] = p.map(|v| (v as usize).min(n - 2));
        let f: [f32; 3] = std::array::from_fn(|k| p[k] - i[k] as f32);
        if self.one_d {
            return std::array::from_fn(|k| (self.data[i[k]][k] * (1.0 - f[k]) + self.data[i[k] + 1][k] * f[k]).clamp(0.0, 1.0));
        }
        let at = |r: usize, g: usize, b: usize| self.data[(i[0] + r) + (i[1] + g) * n + (i[2] + b) * n * n];
        let mut ord = [0usize, 1, 2];
        ord.sort_by(|a, b| f[*b].total_cmp(&f[*a]));
        let mut c = [0usize; 3];
        let v0 = at(0, 0, 0);
        c[ord[0]] = 1;
        let v1 = at(c[0], c[1], c[2]);
        c[ord[1]] = 1;
        let v2 = at(c[0], c[1], c[2]);
        let v3 = at(1, 1, 1);
        let (a, b, d) = (f[ord[0]], f[ord[1]], f[ord[2]]);
        std::array::from_fn(|k| (v0[k] * (1.0 - a) + v1[k] * (a - b) + v2[k] * (b - d) + v3[k] * d).clamp(0.0, 1.0))
    }
}
