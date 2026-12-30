//! The edit copy: read whole, written back with new pixels and every other tag (colour profile, XMP, EXIF) as it was.
use rayon::prelude::*;
use std::collections::BTreeMap;
use std::io::Write;
use std::path::Path;

pub struct Photo { pub w: usize, pub h: usize, /// red, green, blue, 16 bits, encoded
    pub px: Vec<u16>, pub icc: Option<Vec<u8>>, eight: bool, tags: Tags }

/// tag → (type, count, value bytes, little endian)
type Tags = BTreeMap<u16, (u16, u32, Vec<u8>)>;
const EXIF: [u16; 2] = [34665, 34853];

fn size(kind: u16) -> usize { match kind { 3 | 8 => 2, 4 | 9 | 11 | 13 => 4, 5 | 10 | 12 => 8, _ => 1 } }
fn cut(b: &[u8], at: usize, n: usize) -> Option<&[u8]> { b.get(at..at.checked_add(n)?) }

fn read_tags(b: &[u8], at: usize) -> Option<Tags> {
    let n = u16::from_le_bytes(cut(b, at, 2)?.try_into().ok()?) as usize;
    let mut t = Tags::new();
    for i in 0..n {
        let e = cut(b, at + 2 + 12 * i, 12)?;
        let (tag, kind) = (u16::from_le_bytes([e[0], e[1]]), u16::from_le_bytes([e[2], e[3]]));
        let count = u32::from_le_bytes(e[4..8].try_into().ok()?);
        let len = size(kind).checked_mul(count as usize)?;
        let v = if len <= 4 { &e[8..8 + len] } else { cut(b, u32::from_le_bytes(e[8..12].try_into().ok()?) as usize, len)? };
        t.insert(tag, (kind, count, v.to_vec()));
    }
    Some(t)
}
fn long(v: &[u32]) -> (u16, u32, Vec<u8>) { (4, v.len() as u32, v.iter().flat_map(|x| x.to_le_bytes()).collect()) }
fn short(v: &[u16]) -> (u16, u32, Vec<u8>) { (3, v.len() as u32, v.iter().flat_map(|x| x.to_le_bytes()).collect()) }
/// Appends an IFD and its values to `o`, which starts at `base` in the file, and returns where it is.
fn write_tags(o: &mut Vec<u8>, base: usize, tags: &Tags) -> u32 {
    let mut entries = Vec::new();
    for (tag, (kind, count, v)) in tags {
        entries.extend([tag.to_le_bytes(), kind.to_le_bytes()].concat());
        entries.extend(count.to_le_bytes());
        if v.len() <= 4 { let mut p = v.clone(); p.resize(4, 0); entries.extend(p); } else {
            if o.len() % 2 == 1 { o.push(0); }
            entries.extend(((base + o.len()) as u32).to_le_bytes());
            o.extend(v);
        }
    }
    if o.len() % 2 == 1 { o.push(0); }
    let at = (base + o.len()) as u32;
    o.extend((tags.len() as u16).to_le_bytes());
    o.extend(entries);
    o.extend([0; 4]);
    at
}

pub fn read(path: &Path) -> Result<Photo, String> {
    let bad = "Filen kunne ikke læses. Vælg TIFF under External Editing i LightCraft.";
    let b = std::fs::read(path).map_err(|e| format!("Filen kunne ikke åbnes: {e}"))?;
    if !b.starts_with(b"II*\0") { return Err(bad.into()); }
    let at = |i: usize| b.get(i..i + 4).map(|x| u32::from_le_bytes(x.try_into().unwrap()) as usize);
    let mut tags = at(4).and_then(|o| read_tags(&b, o)).ok_or(bad)?;
    // tags that point to more tags cannot be copied as they are: EXIF and GPS are read here, others are left out
    for t in EXIF { if let Some(v) = tags.get(&t).cloned() {
        let sub = v.2.get(..4).and_then(|x| read_tags(&b, u32::from_le_bytes(x.try_into().unwrap()) as usize));
        tags.remove(&t);
        if let Some(mut s) = sub { s.remove(&40965); let mut o = Vec::new(); for (k, (a, c, d)) in s { o.extend(k.to_le_bytes()); o.extend(a.to_le_bytes()); o.extend(c.to_le_bytes()); o.extend(d); } tags.insert(t, (0, 0, o)); }
    }}
    tags.remove(&330);
    let mut d = tiff::decoder::Decoder::new(std::io::Cursor::new(&b)).map_err(|_| bad)?.with_limits(tiff::decoder::Limits::unlimited());
    let (w, h) = d.dimensions().map_err(|_| bad)?;
    if !matches!(d.colortype(), Ok(tiff::ColorType::RGB(8 | 16))) { return Err("Kun RGB-filer i 8 eller 16 bit kan bruges.".into()); }
    let (px, eight) = match d.read_image().map_err(|_| bad)? {
        tiff::decoder::DecodingResult::U16(v) => (v, false),
        tiff::decoder::DecodingResult::U8(v) => (v.into_iter().map(|x| u16::from(x) * 257).collect(), true),
        _ => return Err(bad.into()),
    };
    let (w, h) = (w as usize, h as usize);
    if px.len() != w * h * 3 { return Err(bad.into()); }
    Ok(Photo { w, h, px, icc: tags.get(&34675).map(|t| t.2.clone()), eight, tags })
}

/// Writes `p` with the pixels `px`: to a new file first, so a full disk never costs the photo.
pub fn write(path: &Path, p: &Photo, px: &[u16]) -> Result<(), String> {
    const ROWS: usize = 32;
    let strips: Vec<Vec<u8>> = px.par_chunks(p.w * 3 * ROWS).map(|s| {
        let mut raw = Vec::with_capacity(s.len() * 2);
        for row in s.chunks(p.w * 3) { for i in 0..row.len() {
            if p.eight { let v = |i: usize| ((u32::from(row[i]) + 128) / 257) as u8; raw.push(v(i).wrapping_sub(if i < 3 { 0 } else { v(i - 3) })); }
            else { raw.extend(row[i].wrapping_sub(if i < 3 { 0 } else { row[i - 3] }).to_le_bytes()); }
        }}
        let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::new(4));
        z.write_all(&raw).and_then(|()| z.finish()).expect("memory")
    }).collect();
    let mut at = 8usize;
    let offsets: Vec<u32> = strips.iter().map(|s| { let o = at; at += s.len(); o as u32 }).collect();
    if at > u32::MAX as usize - (1 << 26) { return Err("Billedet er for stort til en TIFF-fil.".into()); }
    let mut tags = p.tags.clone();
    for t in [322, 323, 324, 325, 347] { tags.remove(&t); }
    tags.insert(259, short(&[8]));
    tags.insert(273, long(&offsets));
    tags.insert(278, long(&[ROWS as u32]));
    tags.insert(279, long(&strips.iter().map(|s| s.len() as u32).collect::<Vec<_>>()));
    tags.insert(284, short(&[1]));
    tags.insert(317, short(&[2]));
    let mut tail = Vec::new();
    if at % 2 == 1 { tail.push(0); }
    for t in EXIF { if let Some((_, _, flat)) = tags.get(&t).cloned() {
        let (mut sub, mut i) = (Tags::new(), 0);
        while i + 8 <= flat.len() {
            let (k, a) = (u16::from_le_bytes([flat[i], flat[i + 1]]), u16::from_le_bytes([flat[i + 2], flat[i + 3]]));
            let c = u32::from_le_bytes(flat[i + 4..i + 8].try_into().unwrap());
            let n = size(a) * c as usize;
            sub.insert(k, (a, c, flat[i + 8..i + 8 + n].to_vec()));
            i += 8 + n;
        }
        let o = write_tags(&mut tail, at, &sub);
        tags.insert(t, long(&[o]));
    }}
    let ifd = write_tags(&mut tail, at, &tags);
    let tmp = path.with_extension("korn-tmp");
    let done = (|| {
        let mut f = std::io::BufWriter::new(std::fs::File::create(&tmp)?);
        f.write_all(b"II*\0")?;
        f.write_all(&ifd.to_le_bytes())?;
        for s in &strips { f.write_all(s)?; }
        f.write_all(&tail)?;
        f.into_inner().map_err(|e| e.into_error())?.sync_all()?;
        if let Ok(m) = std::fs::metadata(path) { let _ = std::fs::set_permissions(&tmp, m.permissions()); }
        std::fs::rename(&tmp, path)
    })();
    done.map_err(|e| { let _ = std::fs::remove_file(&tmp); format!("Kunne ikke gemme: {e}") })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn comes_back_the_same() {
        let dir = std::env::temp_dir().join(format!("korn-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for eight in [false, true] {
            let (w, h) = (61, 75);
            let px: Vec<u16> = (0..w * h * 3).map(|i| { let v = (i * 7919 % 65536) as u16; if eight { v / 257 * 257 } else { v } }).collect();
            let mut tags = Tags::new();
            tags.insert(256, long(&[w as u32]));
            tags.insert(257, long(&[h as u32]));
            tags.insert(258, short(&[if eight { 8 } else { 16 }; 3]));
            tags.insert(262, short(&[2]));
            tags.insert(277, short(&[3]));
            tags.insert(700, (1, 5, b"<xmp>".to_vec()));
            tags.insert(34675, (7, 9, vec![9; 9]));
            // an EXIF block with one long and one short value
            let mut e = Vec::new();
            for (k, a, c, d) in [(33437u16, 5u16, 1u32, vec![1u8, 0, 0, 0, 8, 0, 0, 0]), (34855, 3, 1, vec![100, 0])] { e.extend(k.to_le_bytes()); e.extend(a.to_le_bytes()); e.extend(c.to_le_bytes()); e.extend(d); }
            tags.insert(34665, (0, 0, e));
            let p = Photo { w, h, px: px.clone(), icc: None, eight, tags };
            let f = dir.join("a.tif");
            write(&f, &p, &px).unwrap();
            let q = read(&f).unwrap();
            assert!(q.px == px && q.eight == eight && q.icc == Some(vec![9; 9]));
            for t in [700, 34665] { assert_eq!(q.tags[&t], p.tags[&t]); }
            write(&f, &q, &q.px).unwrap();
            assert!(read(&f).unwrap().px == px);
        }
        assert!(read(&dir.join("none.tif")).is_err());
        std::fs::write(dir.join("b.tif"), b"II*\0\xff\xff\xff\xff").unwrap();
        assert!(read(&dir.join("b.tif")).is_err());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
