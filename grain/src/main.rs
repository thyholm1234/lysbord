//! Lysbord Korn: LightCraft's "other editor" for film grain. It opens the edit copy LightCraft makes, and saves it back.
#![cfg_attr(windows, windows_subsystem = "windows")]
mod app;
mod film;
mod grain;
mod icc;
mod store;
mod tif;
use grain::{Look, Settings, Tile};
use rayon::prelude::*;
use std::path::{Path, PathBuf};

const HELP: &str = "lysbord-korn [FOTO.tif]            åbner fotoet
lysbord-korn --film                 viser filmene
lysbord-korn --brug [VALG] FOTO…    lægger korn på uden vindue, med de sidst brugte indstillinger
  --film NAVN  (filmens eget korn; styrke 50 er som filmen)
  --korn FIL|lavet  --styrke 0-100  --størrelse 0.3-5  --farve 0-100  --skygger 0-200  --højlys 0-200";

/// The photo with its grain, at full size.
fn render(p: &tif::Photo, t: &Tile, l: &Look) -> Vec<u16> {
    let mut o = vec![0u16; p.px.len()];
    o.par_chunks_mut(p.w * 3).enumerate().for_each(|(y, row)| for x in 0..p.w {
        let i = (y * p.w + x) * 3;
        let c = l.put(std::array::from_fn(|k| f32::from(p.px[i + k]) / 65535.0), l.grain(t, x, y));
        for k in 0..3 { row[x * 3 + k] = (c[k] * 65535.0 + 0.5) as u16; }
    });
    o
}
/// Reads a photo: as it was before its grain, when it has some from here. Then also with the grain it had.
fn open(path: &Path) -> Result<(tif::Photo, Option<Settings>), String> {
    match store::before(path) { Some((clean, s)) => Ok((tif::read(&clean)?, Some(s))), None => Ok((tif::read(path)?, None)) }
}
fn save(path: &Path, p: &tif::Photo, t: &Tile, s: &Settings) -> Result<(), String> {
    store::keep(path, store::before(path).is_none())?;
    tif::write(path, p, &render(p, t, &Look::new(s, t)))?;
    store::kept(path, s);
    store::remember(s);
    Ok(())
}
fn scan(s: &Settings) -> Result<Option<(Vec<f32>, usize)>, String> { s.scan.as_deref().map(store::read_scan).transpose() }

fn without_window(args: &[String]) -> Result<(), String> {
    let (mut s, mut files, mut i) = (store::last(), Vec::new(), 0);
    while i < args.len() {
        let a = args[i].as_str();
        if !a.starts_with("--") { files.push(PathBuf::from(a)); i += 1; continue; }
        let v = args.get(i + 1).ok_or(HELP)?;
        let n = |lo: f32, hi: f32| v.replace(',', ".").parse::<f32>().ok().filter(|n| (lo..=hi).contains(n)).ok_or(format!("{a} {v}: brug {lo} til {hi}"));
        match a {
            "--film" => s = Settings::of_film(film::find(v).ok_or(format!("{v} findes ikke. Se navnene med: lysbord-korn --film"))?, s.seed),
            "--korn" => { if s.film.is_some() { s = Settings { seed: s.seed, ..Settings::default() }; } s.scan = (v != "lavet").then(|| v.into()); }
            "--styrke" => s.amount = n(0.0, 100.0)?,
            "--størrelse" => s.size = n(0.3, 5.0)?,
            "--farve" => s.colour = n(0.0, 100.0)?,
            "--skygger" => s.shadows = n(0.0, 200.0)?,
            "--højlys" => s.highlights = n(0.0, 200.0)?,
            _ => return Err(HELP.into()),
        }
        i += 2;
    }
    if files.is_empty() { return Err(HELP.into()); }
    let sc = scan(&s)?;
    for f in files {
        let (p, _) = open(&f)?;
        save(&f, &p, &Tile::new(&s, sc.as_ref(), p.w.max(p.h))?, &s)?;
        println!("{}", f.display());
    }
    Ok(())
}
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let r = match args.first().map(String::as_str) {
        Some("--brug") => without_window(&args[1..]),
        Some("--film") => { for f in film::FILMS.iter() { println!("{}", f.name); } Ok(()) }
        Some("--help" | "-h") => { println!("{HELP}"); Ok(()) }
        a => app::run(a.map(PathBuf::from)),
    };
    if let Err(e) = r { eprintln!("{e}"); std::process::exit(1); }
}
