//! The Radio app: a boombox by the bay, the station it plays, how loud, and
//! the stations as tiles. Logical phone units (320 wide), as network.rs.
use super::Canvas;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tile {
    pub letters: String,
    pub ground: u32,
    pub ink: u32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Radio {
    pub on: bool,
    pub name: String,
    pub about: String,
    pub song: String,
    /// 0 to 10.
    pub volume: u8,
    pub tiles: Vec<Tile>,
    pub chosen: usize,
    pub hints: [String; 2],
    pub keys: String,
    pub notice: Option<String>,
}

const NIGHT: u32 = 0x120c2b;
const DARK: u32 = 0x070d1d;
const WHITE: u32 = 0xffffff;
const SOFT: u32 = 0xc3cde6;
const DIM: u32 = 0x59627c;
const PINK: u32 = 0xf0447c;
const GREEN: u32 = 0x24d07a;
const GOLD: u32 = 0xf5b82e;
const ACROSS: usize = 4;
const ROWS: usize = 2;
const SIDE: usize = 512;

fn boombox() -> Option<&'static [u8]> {
    static ALL: std::sync::OnceLock<Option<Vec<u8>>> = std::sync::OnceLock::new();
    ALL.get_or_init(|| super::super::png::icon_rgba(include_bytes!("icons/boombox.png")).filter(|p| (p.0 as usize, p.1 as usize) == (SIDE, SIDE)).map(|p| p.2)).as_deref()
}

fn mix(a: u32, b: u32, k: f32) -> u32 {
    (0..3).fold(0, |all, i| {
        let c = |v: u32| (v >> (16 - 8 * i) & 0xff) as f32;
        all << 8 | (c(a) + (c(b) - c(a)) * k).round() as u32
    })
}

fn tile(c: &mut Canvas, t: &Tile, x: f32, y: f32, side: f32, on: bool) {
    let dim = |v: u32| if on { v } else { mix(v, NIGHT, 0.6) };
    c.block(x, y, side, side, side * 0.22, dim(mix(t.ground, 0, 0.2)));
    c.block(x, y, side, side * 0.93, side * 0.22, dim(t.ground));
    let size = side * if t.letters.chars().count() > 1 { 0.36 } else { 0.5 };
    c.print(x + side / 2., y + side / 2. - size * 0.72, side - 4., size, 800, dim(t.ink), &t.letters, 1);
}

pub(super) fn paint(c: &mut Canvas, r: &Radio) {
    c.block(0., 0., 320., 640., 0., NIGHT);
    if let Some(p) = boombox() {
        let n = c.px(320.).max(1);
        for y in 0..n {
            for x in 0..n {
                let i = (y as usize * SIDE / n as usize * SIDE + x as usize * SIDE / n as usize) * 4;
                c.blend(x, y, u32::from(p[i]) << 16 | u32::from(p[i + 1]) << 8 | u32::from(p[i + 2]), 1.);
            }
        }
    }
    c.print(18., 34., 150., 21., 700, WHITE, &larp_i18n::tr("Radio"), 0);
    c.block(240., 34., 64., 27., 13.5, DARK);
    c.print(264., 40., 34., 12.5, 700, if r.on { WHITE } else { SOFT }, &larp_i18n::tr(if r.on { "ON" } else { "OFF" }), 1);
    c.block(281., 37.5, 20., 20., 10., if r.on { GREEN } else { DIM });
    c.block(290., 41., 2., 8., 1., WHITE);
    // Its little screens: the station, and the sound.
    if r.on {
        if let Some(t) = r.tiles.get(r.chosen) {
            tile(c, t, 128., 178., 64., true);
        }
        for i in 0..14 {
            let h = 3. + ((i * 7 + r.chosen * 5 + 3) % 13) as f32;
            c.block(118.5 + i as f32 * 6.1, 161. - h, 3.6, h, 1.5, GREEN);
        }
        c.block(152.6, 263.6, 14.2, 16.8, 3., GREEN);
    } else {
        c.print(160., 201., 60., 16., 800, DIM, &larp_i18n::tr("OFF"), 1);
    }
    c.print(160., 312., 296., 26., 800, WHITE, &r.name, 1);
    c.print(160., 346., 296., 13., 600, SOFT, &r.about, 1);
    c.print(160., 366., 296., 13.5, 700, GOLD, &r.song, 1);
    // How loud.
    c.block(34., 399., 5., 8., 1., SOFT);
    for i in 0..6 {
        c.block(39. + i as f32, 399. - i as f32 * 0.8, 1.4, 8. + i as f32 * 1.6, 0., SOFT);
    }
    c.block(60., 400., 220., 7., 3.5, 0x2f2a48);
    let to = 220. * f32::from(r.volume.min(10)) / 10.;
    if to > 0. {
        c.block(60., 400., to.max(7.), 7., 3.5, if r.on { PINK } else { DIM });
    }
    c.block(60. + to - 7., 396.5, 14., 14., 7., WHITE);
    // The stations, the rows moving along with the chosen one.
    let rows = r.tiles.len().div_ceil(ACROSS);
    let first = (r.chosen / ACROSS).saturating_sub(usize::from(r.chosen / ACROSS + 1 >= rows)).min(rows.saturating_sub(ROWS));
    for (i, t) in r.tiles.iter().enumerate().skip(first * ACROSS).take(ACROSS * ROWS) {
        let (x, y) = (24. + (i % ACROSS) as f32 * 71.3, 428. + (i / ACROSS - first) as f32 * 72.);
        if i == r.chosen {
            c.block(x - 4.5, y - 4.5, 67., 67., 16., if r.on { GOLD } else { DIM });
            c.block(x - 2., y - 2., 62., 62., 14., NIGHT);
        }
        tile(c, t, x, y, 58., r.on);
    }
    if rows > ROWS {
        let h = 130. * ROWS as f32 / rows as f32;
        c.block(310., 428., 3., 130., 1.5, 0x2f2a48);
        c.block(310., 428. + 130. * first as f32 / rows as f32, 3., h, 1.5, SOFT);
    }
    c.print(160., 582., 290., 12., 600, SOFT, &r.keys, 1);
    c.print(18., 604., 150., 13., 600, SOFT, &r.hints[0], 0);
    c.print(302., 604., 120., 13., 600, SOFT, &r.hints[1], 2);
    if let Some(line) = &r.notice {
        c.toast(line);
    }
}
