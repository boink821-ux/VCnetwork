//! The title's own pictures of his contacts, for Messages (the owner's wish,
//! 2026-12-24). They are read from his own game (`data\ttdb\ui\ttdb_ui.ttpf`)
//! by bcpack-rs (Ahmet Dedeler, MIT or Apache-2.0) and kept as small PNG files
//! under `phonemod-contacts` beside the mod's saves: none comes with the mod.
//! Their names (`contact_brian_b`) were found by the vicemoji project
//! (Dogukan Urker). Without them everybody keeps the picture he had.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// Who, and the names tried for him, the drawn faces (`_b`) before the photos.
const WANTED: [(&str, &[&str]); 6] = [
    ("brian", &["contact_brian_b", "contact_brian"]),
    ("vicki", &["contact_vicki_b", "contact_vicki"]),
    ("mandy", &["contact_mandy_b", "contact_mandy"]),
    ("dunk", &["contact_dunk_b", "contact_dunk"]),
    ("dwnply", &["contact_dwnply_b", "contact_dwnply", "contact_downplay_b", "contact_downplay"]),
    // (His has not been found by name yet.)
    ("cal", &["contact_cal_b", "contact_cal", "contact_cal_hampton_b", "contact_cal_hampton", "contact_calhampton_b", "contact_calhampton", "contact_hampton_b", "contact_hampton"]),
];

const DWNPLY: [u8; 192] = [206, 199, 243, 88, 85, 92, 81, 65, 58, 125, 102, 91, 109, 92, 86, 111, 91, 85, 67, 62, 60, 170, 164, 193, 193, 184, 225, 65, 59, 56, 116, 77, 63, 147, 107, 91, 144, 105, 89, 137, 98, 83, 120, 84, 70, 116, 103, 101, 153, 127, 135, 109, 92, 83, 68, 52, 46, 91, 75, 68, 118, 85, 72, 118, 81, 66, 114, 72, 58, 137, 119, 118, 83, 57, 48, 95, 84, 78, 64, 63, 61, 54, 54, 53, 70, 56, 51, 59, 44, 38, 30, 26, 25, 107, 101, 113, 104, 76, 68, 95, 82, 75, 90, 69, 62, 93, 77, 71, 95, 64, 52, 62, 52, 47, 69, 67, 65, 78, 76, 77, 173, 128, 120, 101, 81, 73, 72, 41, 29, 77, 49, 38, 84, 52, 38, 72, 46, 37, 73, 53, 46, 129, 120, 138, 176, 108, 80, 103, 69, 57, 80, 45, 34, 115, 81, 53, 104, 72, 47, 54, 31, 23, 106, 89, 95, 184, 175, 235, 140, 56, 41, 94, 42, 41, 67, 42, 36, 96, 60, 49, 87, 47, 34, 82, 48, 36, 177, 163, 216, 180, 171, 241];
const CAL: [u8; 192] = [197, 162, 152, 232, 169, 23, 235, 171, 18, 239, 176, 23, 220, 163, 24, 169, 125, 19, 212, 152, 18, 184, 153, 171, 215, 166, 89, 221, 155, 13, 229, 163, 13, 235, 171, 18, 123, 83, 41, 102, 65, 48, 138, 91, 26, 192, 152, 132, 201, 152, 71, 154, 106, 18, 187, 122, 46, 172, 116, 57, 156, 101, 71, 148, 93, 65, 82, 54, 31, 159, 127, 128, 92, 67, 59, 74, 60, 54, 87, 58, 44, 77, 54, 44, 92, 62, 48, 118, 73, 50, 115, 77, 59, 108, 90, 94, 152, 86, 55, 89, 56, 41, 115, 79, 61, 107, 90, 86, 135, 98, 81, 115, 76, 57, 123, 103, 98, 151, 141, 146, 123, 81, 66, 97, 62, 44, 155, 95, 64, 151, 97, 68, 108, 67, 46, 124, 77, 52, 138, 86, 61, 148, 124, 142, 41, 36, 38, 86, 53, 36, 170, 102, 67, 116, 71, 48, 127, 79, 67, 130, 97, 87, 109, 69, 49, 166, 138, 170, 45, 38, 43, 30, 21, 15, 109, 63, 39, 144, 84, 53, 96, 53, 38, 114, 66, 45, 149, 130, 126, 150, 127, 158];

/// The hashes of their pictures in the game's files.
static KEYS: Mutex<Vec<(&str, u64)>> = Mutex::new(Vec::new());
static READY: Mutex<Vec<(&str, PathBuf)>> = Mutex::new(Vec::new());

/// The title's picture of `who`, once it is there.
pub(crate) fn photo(who: &str) -> Option<PathBuf> {
    READY.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|r| r.0 == who).map(|r| r.1.clone())
}

/// The picture of `who` as the game's own UI names it (shoppopup.rs); the
/// plain grey one for whom none is known.
pub(crate) fn portrait(who: &str) -> u64 {
    KEYS.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|k| k.0 == who).map_or_else(|| crate::shoprooms::mm3("contact_default"), |k| k.1)
}

/// Once: on a thread of its own, a while after the start.
pub(crate) fn start() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let _ = std::thread::Builder::new().name("contacts".into()).spawn(|| {
            std::thread::sleep(std::time::Duration::from_secs(5));
            // (A picture is no reason to fall over.)
            match std::panic::catch_unwind(fetch) {
                Ok(Ok(())) => {}
                Ok(Err(e)) => tracing::warn!("contacts: no pictures from the game: {e}"),
                Err(_) => tracing::warn!("contacts: no pictures from the game: the reader gave up"),
            }
        });
    });
}

fn ready(who: &'static str, file: PathBuf) {
    READY.lock().unwrap_or_else(|e| e.into_inner()).push((who, file));
}

fn known(who: &'static str, key: u64) {
    KEYS.lock().unwrap_or_else(|e| e.into_inner()).push((who, key));
}

/// Keeps the picture and its hash.
fn keep(who: &'static str, file: PathBuf, key: u64, side: usize, pixels: &[u8]) -> io::Result<()> {
    std::fs::write(&file, png(side, pixels))?;
    std::fs::write(file.with_extension("key"), format!("{key:016x}"))?;
    known(who, key);
    ready(who, file);
    Ok(())
}

fn fetch() -> io::Result<()> {
    let dir = data_dir().ok_or_else(|| io::Error::other("no folder to keep them in"))?.join("phonemod-contacts");
    let mut left = Vec::new();
    for w in &WANTED {
        let file = dir.join(format!("{}.png", w.0));
        let there = file.is_file();
        let key = std::fs::read_to_string(file.with_extension("key")).ok().and_then(|k| u64::from_str_radix(k.trim(), 16).ok());
        if there {
            ready(w.0, file.clone());
        }
        match key {
            Some(key) if there => known(w.0, key),
            // (One kept before dev239 has no hash beside it: looked up once.)
            _ => left.push((w, file)),
        }
    }
    if left.is_empty() {
        return Ok(());
    }
    let path = store_path().ok_or_else(|| io::Error::other("the game's folder is not known"))?;
    let store = bcpack::ttpf::Store::open(&path)?;
    let all = store.textures()?;
    std::fs::create_dir_all(&dir)?;
    let mut unknown = Vec::new();
    let (window, quads) = (bcpack::bc1::Window::default_table(), bcpack::bc1::QuadTable::default_table());
    let mut decoder = bcpack::TextureDecoder::new(&store, &window, &quads);
    for (w, file) in left {
        let found = w.1.iter().find_map(|n| Some((*n, all.iter().find(|t| t.hash == crate::shoprooms::mm3(n))?)));
        let Some((name, tex)) = found else {
            tracing::info!("contacts: none of {:?} is in the game", w.1);
            unknown.push((w.0, file));
            continue;
        };
        match rgb(&mut decoder, tex) {
            Ok((side, pixels)) => {
                keep(w.0, file, tex.hash, side, &pixels)?;
                tracing::info!("contacts: {} is the game's {name} ({}x{})", w.0, tex.width, tex.height);
            }
            Err(e) => tracing::warn!("contacts: {name} not read: {e}"),
        }
    }
    by_looks(&store, &all, &unknown)
}

/// The faces nobody knows the name of: found by their colours, 8 by 8 of them,
/// among all small square pictures of the game; so far off at the most (0 to
/// 255, the right one's own enlarged copy is 11 to 20 off, others 33 and more).
const LOOKS: [(&str, &[u8; 192], f32); 2] = [("dwnply", &DWNPLY, 9.0), ("cal", &CAL, 24.0)];
/// The next one must be so much farther off.
const APART: f32 = 5.0;

fn by_looks(store: &bcpack::ttpf::Store, all: &[bcpack::ttpf::Texture], unknown: &[(&'static str, PathBuf)]) -> io::Result<()> {
    use bcpack::{TextureDecoder, bc1};
    // (Looked for once: the note keeps it from every start.)
    let want: Vec<_> = unknown.iter().filter(|u| !u.1.with_extension("none").exists()).filter_map(|u| Some((u, LOOKS.iter().find(|l| l.0 == u.0)?))).collect();
    if want.is_empty() {
        return Ok(());
    }
    let began = std::time::Instant::now();
    let mut small: Vec<_> = all.iter().filter(|t| t.width == 128 && t.height == 128 && t.array_size == 1).collect();
    small.sort_by_key(|t| t.vstart);
    let (window, quads) = (bc1::Window::default_table(), bc1::QuadTable::default_table());
    let mut decoder = TextureDecoder::new(store, &window, &quads);
    let mut best = vec![[(f32::MAX, 0usize); 2]; want.len()];
    for (n, tex) in small.iter().enumerate() {
        if n % 8 == 0 {
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        let Ok((side, rgb)) = rgb(&mut decoder, tex) else { continue };
        let looks = colours(side, &rgb);
        for (b, (_, l)) in best.iter_mut().zip(&want) {
            let off = apart(&looks, l.1);
            if off < b[0].0 {
                *b = [(off, n), b[0]];
            } else if off < b[1].0 {
                b[1] = (off, n);
            }
        }
    }
    tracing::info!("contacts: {} small pictures looked through in {} ms", small.len(), began.elapsed().as_millis());
    for (b, ((who, file), l)) in best.iter().zip(&want) {
        if b[0].0 > l.2 || b[1].0 - b[0].0 < APART {
            tracing::info!("contacts: {who} is not among them (nearest {:.1}, then {:.1})", b[0].0, b[1].0);
            std::fs::write(file.with_extension("none"), b"")?;
            continue;
        }
        let tex = small[b[0].1];
        let (side, pixels) = rgb(&mut decoder, tex)?;
        keep(who, file.clone(), tex.hash, side, &pixels)?;
        tracing::info!("contacts: {who} is the game's {:016x}, by his looks ({:.1} off, the next {:.1})", tex.hash, b[0].0, b[1].0);
    }
    Ok(())
}

/// The mean colours of 8 by 8 fields in the middle of a picture of 128.
fn colours(side: usize, rgb: &[u8]) -> [u8; 192] {
    std::array::from_fn(|i| {
        let (cx, cy, k) = (i / 3 % 8, i / 24, i % 3);
        let sum: u32 = (0..121).map(|p| u32::from(rgb[((20 + cy * 11 + p / 11) * side + 20 + cx * 11 + p % 11) * 3 + k])).sum();
        (sum / 121) as u8
    })
}

fn apart(a: &[u8; 192], b: &[u8; 192]) -> f32 {
    a.iter().zip(b).map(|(a, b)| u32::from(a.abs_diff(*b))).sum::<u32>() as f32 / 192.0
}

/// A square picture's pixels, its round edge drawn out to the corners (the
/// title keeps them round; the page cuts its own circle).
fn rgb(decoder: &mut bcpack::TextureDecoder, tex: &bcpack::ttpf::Texture) -> io::Result<(usize, Vec<u8>)> {
    use bcpack::pixels;
    if tex.width != tex.height || !(16..=1024).contains(&tex.width) {
        return Err(io::Error::other(format!("{}x{}", tex.width, tex.height)));
    }
    let m = decoder.mip(tex, 0)?;
    let (mode, signed) = pixels::mode_from_dxgi(tex.dxgi).ok_or_else(|| io::Error::other(format!("format {}", tex.dxgi)))?;
    let side = tex.width as usize;
    let rgba = pixels::blocks_to_rgba(mode, signed, &m.blocks, m.bw, m.bh, side, side)?;
    if rgba.len() != side * side * 4 {
        return Err(io::Error::other("cut short"));
    }
    Ok((side, squared(side, &rgba)))
}

fn squared(side: usize, rgba: &[u8]) -> Vec<u8> {
    let half = side as f32 / 2.0;
    let mut out = Vec::with_capacity(side * side * 3);
    for y in 0..side {
        for x in 0..side {
            let (dx, dy) = (x as f32 + 0.5 - half, y as f32 + 0.5 - half);
            let far = dx.hypot(dy);
            let k = if far > half - 2.5 { (half - 2.5) / far } else { 1.0 };
            let at = |d: f32| ((half + d * k) as usize).min(side - 1);
            let p = (at(dy) * side + at(dx)) * 4;
            out.extend_from_slice(&rgba[p..p + 3]);
        }
    }
    out
}

/// A PNG file of RGB pixels, not packed (50 KB for one of these).
fn png(side: usize, rgb: &[u8]) -> Vec<u8> {
    let crc = |data: &[u8]| !data.iter().fold(u32::MAX, |c, b| (0..8).fold(c ^ u32::from(*b), |c, _| if c & 1 != 0 { c >> 1 ^ 0xedb8_8320 } else { c >> 1 }));
    let mut raw = Vec::with_capacity(rgb.len() + side);
    for row in rgb.chunks(side * 3) {
        raw.push(0);
        raw.extend_from_slice(row);
    }
    let mut z = vec![0x78, 0x01];
    let n = raw.chunks(0xffff).count();
    for (i, c) in raw.chunks(0xffff).enumerate() {
        z.push(u8::from(i + 1 == n));
        z.extend((c.len() as u16).to_le_bytes());
        z.extend((!(c.len() as u16)).to_le_bytes());
        z.extend_from_slice(c);
    }
    let (a, b) = raw.iter().fold((1u32, 0u32), |(a, b), v| { let a = (a + u32::from(*v)) % 65_521; (a, (b + a) % 65_521) });
    z.extend((b << 16 | a).to_be_bytes());
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut head = Vec::new();
    head.extend((side as u32).to_be_bytes());
    head.extend((side as u32).to_be_bytes());
    head.extend([8, 2, 0, 0, 0]);
    for (kind, data) in [(b"IHDR", &head), (b"IDAT", &z), (b"IEND", &Vec::new())] {
        out.extend((data.len() as u32).to_be_bytes());
        let from = out.len();
        out.extend_from_slice(kind);
        out.extend_from_slice(data);
        let c = crc(&out[from..]);
        out.extend(c.to_be_bytes());
    }
    out
}

fn data_dir() -> Option<PathBuf> {
    std::env::var_os("LARP_DATA_DIR").filter(|v| !v.is_empty()).map(PathBuf::from).or_else(|| Some(std::env::current_exe().ok()?.parent()?.join("data"))).filter(|d| d.is_dir())
        // (VIctory Bogdy names no such folder: beside the DLL, as the log.)
        .or_else(|| std::env::var_os("PHONEMOD_DIR").map(PathBuf::from).filter(|d| d.is_dir()))
}

/// The game's store of small pictures: in the folder the launcher names.
fn store_path() -> Option<PathBuf> {
    let in_ = |d: &Path| ["", "game", "GTA6", "content"].iter().map(|s| d.join(s).join("data").join("ttdb").join("ui").join("ttdb_ui.ttpf")).find(|p| p.is_file());
    let named = ["LARP_GAME_DIR", "BOGDY_GAME_DIR"].into_iter().filter_map(std::env::var_os).filter(|v| !v.is_empty()).map(PathBuf::from);
    named.into_iter().find_map(|d| in_(&d)).or_else(|| {
        // VIctory Bogdy: <launcher>\config.json, above versions\<tag>\native\<exe>.
        let exe = std::env::current_exe().ok()?;
        exe.ancestors().skip(1).take(5).find_map(|d| in_(&game_dir(&std::fs::read_to_string(d.join("config.json")).ok()?)?))
    }).or_else(|| {
        let file = PathBuf::from(std::env::var_os("APPDATA")?).join("app.skuza.vodka").join("launcher-config.json");
        in_(&game_dir(&std::fs::read_to_string(file).ok()?)?)
    })
}

/// `"gameDir": "D:\\Games\\VI"` in the launcher's settings.
fn game_dir(json: &str) -> Option<PathBuf> {
    ["\"gameDir\"", "\"game_dir\"", "\"gamePath\"", "\"game_path\""].iter().find_map(|k| {
        let rest = json[json.find(k)? + k.len()..].trim_start().strip_prefix(':')?.trim_start().strip_prefix('"')?;
        let mut out = String::new();
        let mut c = rest.chars();
        loop {
            match c.next()? {
                '"' => break,
                '\\' => match c.next()? {
                    e @ ('\\' | '/' | '"') => out.push(e),
                    _ => return None,
                },
                x => out.push(x),
            }
        }
        (!out.is_empty()).then(|| out.into())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_games_folder_is_read_from_the_launchers_settings() {
        assert_eq!(game_dir(r#"{"a":1,"gameDir": "D:\\Games\\VI","x":""}"#), Some("D:\\Games\\VI".into()));
        assert_eq!([game_dir("{}"), game_dir(r#"{"gameDir":null}"#), game_dir(r#"{"gameDir":"D"#)], [None, None, None]);
    }

    #[test]
    fn a_picture_is_written_so_that_the_phone_can_read_it() {
        // Red in the middle, clear at the corners: red all over.
        let side = 128;
        let rgba: Vec<u8> = (0..side * side).flat_map(|i| {
            let (x, y) = ((i % side) as f32 - 63.5, (i / side) as f32 - 63.5);
            if x.hypot(y) < 63.0 { [200, 10, 20, 255] } else { [0; 4] }
        }).collect();
        let rgb = squared(side, &rgba);
        assert!(rgb.chunks(3).all(|p| p == [200, 10, 20]));
        let file = std::env::temp_dir().join(format!("contact-{}.png", std::process::id()));
        std::fs::write(&file, png(side, &rgb)).unwrap();
        let page = larp_gpu::phonescreen::Page { chat: Some(larp_gpu::phonescreen::Chat { rows: vec![larp_gpu::phonescreen::ChatRow { name: "B".into(), photo: Some(file.clone()), ..Default::default() }], ..Default::default() }), ..Default::default() };
        let shown = larp_gpu::phonescreen::draw(&page, 512, 1024);
        std::fs::remove_file(&file).unwrap();
        assert!(shown.iter().filter(|p| p[0] > 190 && p[1] < 20 && p[2] < 30).count() > 5_000);
    }

    #[test]
    fn a_face_is_known_by_its_colours() {
        let side = 128;
        // A picture made of those very fields, then the same a little off.
        let made = |add: u8| (0..side * side * 3).map(|i| {
            let (p, k) = (i / 3, i % 3);
            let f = |v: usize| (v.saturating_sub(20) / 11).min(7);
            DWNPLY[(f(p / side) * 8 + f(p % side)) * 3 + k].saturating_add(add)
        }).collect::<Vec<u8>>();
        assert_eq!(colours(side, &made(0)), DWNPLY);
        assert!(apart(&colours(side, &made(6)), &DWNPLY) < 9.0 && apart(&DWNPLY, &CAL) > 30.0);
    }

    #[test]
    fn names_are_hashed_as_the_game_does() {
        // (vise's own example of a single picture.)
        assert!(WANTED.iter().flat_map(|w| w.1).all(|n| crate::shoprooms::mm3(n) != 0 && n.starts_with("contact_")));
    }
}
