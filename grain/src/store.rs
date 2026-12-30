//! What is kept between visits: the last settings, the user's own grain, and each photo as it was before its grain, so
//! that opening an edited copy again starts from the clean picture.
use crate::grain::Settings;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::path::{Path, PathBuf};

const KEEP: usize = 10;
fn dir(var: &str, home: &str) -> PathBuf {
    let d = std::env::var_os(var).filter(|v| !v.is_empty()).map(PathBuf::from).unwrap_or_else(|| {
        PathBuf::from(std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).unwrap_or_default()).join(home)
    }).join("lysbord-korn");
    let _ = std::fs::create_dir_all(&d);
    d
}
fn load<T: DeserializeOwned>(p: &Path) -> Option<T> { serde_json::from_slice(&std::fs::read(p).ok()?).ok() }
fn save<T: Serialize>(p: &Path, v: &T) { if let Ok(b) = serde_json::to_vec_pretty(v) { let _ = std::fs::write(p, b); } }

pub fn last() -> Settings { load(&dir("XDG_CONFIG_HOME", ".config").join("sidste.json")).unwrap_or_default() }
pub fn remember(s: &Settings) { save(&dir("XDG_CONFIG_HOME", ".config").join("sidste.json"), s); }

/// The user's own grain pictures.
pub fn scans() -> Vec<PathBuf> {
    let mut v: Vec<_> = std::fs::read_dir(dir("XDG_DATA_HOME", ".local/share")).into_iter().flatten().flatten().map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| ["png", "jpg", "jpeg", "tif", "tiff", "webp"].contains(&e.to_string_lossy().to_lowercase().as_str()))).collect();
    v.sort();
    v
}
/// Reads a scan as brightness 0..1 and its width.
pub fn read_scan(p: &Path) -> Result<(Vec<f32>, usize), String> {
    let i = image::ImageReader::open(p).and_then(|r| r.with_guessed_format()).map_err(|e| e.to_string()).and_then(|r| r.decode().map_err(|e| e.to_string()))
        .map_err(|_| "Kornbilledet kunne ikke læses. Brug PNG, JPEG, TIFF eller WebP.".to_string())?.into_luma16();
    let w = i.width() as usize;
    Ok((i.into_raw().into_iter().map(|v| f32::from(v) / 65535.0).collect(), w))
}
/// Copies a scan into the user's own grain, once it is known to work.
pub fn add_scan(p: &Path) -> Result<PathBuf, String> {
    let s = read_scan(p)?;
    crate::grain::Tile::new(&Settings { size: 1.0, ..Default::default() }, Some(&s), 6000)?;
    let d = dir("XDG_DATA_HOME", ".local/share");
    let (stem, ext) = (p.file_stem().unwrap_or_default().to_string_lossy().to_string(), p.extension().unwrap_or_default().to_string_lossy().to_string());
    let to = (1..).map(|n| d.join(if n == 1 { format!("{stem}.{ext}") } else { format!("{stem} {n}.{ext}") })).find(|t| !t.exists()).unwrap();
    std::fs::copy(p, &to).map_err(|e| format!("Kunne ikke gemme kornet: {e}"))?;
    Ok(to)
}

#[derive(Serialize, Deserialize)]
struct Before { len: u64, time: u128, settings: Settings }
fn stamp(p: &Path) -> Option<(u64, u128)> { let m = std::fs::metadata(p).ok()?; Some((m.len(), m.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_nanos())) }
fn place(photo: &Path) -> PathBuf {
    let full = std::fs::canonicalize(photo).unwrap_or_else(|_| photo.into());
    let h = full.to_string_lossy().bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3));
    dir("XDG_CACHE_HOME", ".cache").join(format!("{h:016x}.tif"))
}
/// The clean picture and the grain it was given, when `photo` is still as it was saved here.
pub fn before(photo: &Path) -> Option<(PathBuf, Settings)> {
    let clean = place(photo);
    let b: Before = load(&clean.with_extension("json"))?;
    (stamp(photo) == Some((b.len, b.time)) && clean.is_file()).then_some((clean, b.settings))
}
/// Call before writing over `photo`; `clean`: it has no grain from here yet. The old file lives on under another name
/// where the disk allows it, so nothing is copied.
pub fn keep(photo: &Path, clean: bool) -> Result<(), String> {
    if !clean { return Ok(()); }
    let to = place(photo);
    let _ = std::fs::remove_file(&to);
    std::fs::hard_link(photo, &to).or_else(|_| std::fs::copy(photo, &to).map(|_| ())).map_err(|e| format!("Kunne ikke gemme billedet uden korn: {e}"))
}
/// Call after.
pub fn kept(photo: &Path, s: &Settings) {
    if let Some((len, time)) = stamp(photo) { save(&place(photo).with_extension("json"), &Before { len, time, settings: s.clone() }); }
    let mut all: Vec<_> = std::fs::read_dir(dir("XDG_CACHE_HOME", ".cache")).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "json"))
        .filter_map(|p| Some((std::fs::metadata(&p).ok()?.modified().ok()?, p))).collect();
    all.sort();
    for (_, p) in all.iter().rev().skip(KEEP) { let _ = std::fs::remove_file(p); let _ = std::fs::remove_file(p.with_extension("tif")); }
}
