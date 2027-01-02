//! A page of the shop's phone app drawn into pixels, in the look of the
//! title's own phone apps (phone-mod\PHONEAPP.md: a dark page, a header
//! with a back mark and the title in the middle, rounded row cards, the
//! chosen one ringed in white, round icon badges, dark price chips).
//! Text is the system's Segoe UI through GDI (grey-scale smoothing); the
//! icons are Segoe UI Symbol's; pictures are the catalogue's PNG files.
//! Lengths are given for a screen 360 units wide and scaled to the
//! target's width.

use std::path::PathBuf;

use super::text::{Font, Surface};

#[path = "alarm.rs"]
mod alarm;
pub use alarm::Alarm;
#[path = "quit.rs"]
mod quit;
pub use quit::Quit;
#[path = "network.rs"]
mod network;
#[path = "alley.rs"]
mod alley;
#[path = "hits.rs"]
mod hits;
#[path = "ranks.rs"]
mod ranks;
pub use alley::{Alley, Line as AlleyLine, Order as AlleyOrder, Pic as AlleyPic};
pub use ranks::{Rank, Ranks};
pub use hits::{File as HitFile, Hits, Line as HitLine, Step as HitStep};
#[path = "help.rs"]
mod help;
pub use help::{Help, Lesson, Topic};
#[path = "tunes.rs"]
mod tunes;
pub use tunes::{Kind, Tune, Tunes};
pub use network::{ACROSS, AppIcon, Network};
#[path = "bank.rs"]
mod bank;
#[path = "empire.rs"]
pub mod empire;
#[path = "chat.rs"]
mod chat;
pub use chat::{Bubble, Chat, ChatRow, Side};
pub use bank::Bank;
#[path = "desk.rs"]
mod desk;
pub use desk::term::{Light, Term, TermAct, TermBody, TermBox, TermCard, TermRow, TermSide};
pub use desk::{DOWN as DESK_DOWN, Desk, Moving, WIDE};
#[path = "shillow.rs"]
mod shillow;
pub use shillow::{Holding, Listing, Shillow, Sketch, Tone, View as ShillowView};

/// Another mod's app: its name under the grid and its round icon, square
/// RGBA rows of side `side`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuestIcon {
    pub name: String,
    pub side: u32,
    pub rgba: Vec<[u8; 4]>,
}

/// What a row is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowKind {
    /// A card: icon, label, a second line, a value or a mark on the right.
    Item,
    /// A small heading between cards.
    Header,
    /// A card in the accent colour (the action of a detail page).
    Button,
    /// A card of text lines (what the item is, how it is paid).
    Note,
    /// A bar: the label, the value on the right (`value`), the bar filled
    /// to `fill` (0..1) below them.
    Bar,
    /// Choices side by side: the names in `label`, a line each, the one in
    /// force by its number in `fill`.
    Chips,
    /// A line of state, not selectable: the label and its value on the
    /// right ("Equipment  Bought").
    State,
}

/// A face beside a text: its side.
const FACE: f32 = 78.0;

/// One row of a page.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub kind: RowKind,
    /// A symbol (Segoe UI Symbol) in the row's badge.
    pub icon: Option<char>,
    pub label: String,
    /// The second line.
    pub detail: Option<String>,
    /// Shown on the right (a price); a chevron when none and `more`.
    pub value: Option<String>,
    pub more: bool,
    /// A chip beside the label ("Owned").
    pub tag: Option<String>,
    /// A button that does nothing now: drawn dimmed.
    pub disabled: bool,
    /// A bar's fill, 0..1.
    pub fill: f32,
    /// A photo shown small at the row's start (in place of the icon).
    pub thumb: Option<PathBuf>,
    /// A face in a ring, at the start of a card or beside a text.
    pub face: Option<AppIcon>,
}

impl Row {
    pub fn item(icon: Option<char>, label: impl Into<String>) -> Row {
        Row { kind: RowKind::Item, icon, label: label.into(), detail: None, value: None, more: false, tag: None, disabled: false, fill: 0.0, thumb: None, face: None }
    }

    pub fn of(kind: RowKind, icon: Option<char>, label: impl Into<String>) -> Row {
        Row { kind, ..Row::item(icon, label) }
    }
}

/// A page: its title, its rows (all of them; the page scrolls to keep the
/// chosen one in view), the chosen row, an optional picture above the
/// rows, an optional notice, and a line at the bottom.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Page {
    /// Shown on a computer's screen, not the phone's (desk.rs).
    pub desk: Option<Desk>,
    /// The Master Terminal, over that whole screen (desk_term.rs).
    pub term: Option<Term>,
    /// A whole picture given as it is (another mod's app).
    pub raw: Option<std::sync::Arc<Vec<[u8; 4]>>>,
    /// The other mod's tile on the home screen: its icon, its slot, and
    /// whether the title's cursor is on it.
    pub guest_icon: Option<std::sync::Arc<GuestIcon>>,
    pub guest_slot: Option<u8>,
    pub guest_selected: bool,
    /// The bed's alarm (alarm.rs).
    pub alarm: Option<Alarm>,
    /// "Done for tonight?" (quit.rs).
    pub quit: Option<Quit>,
    /// The network's own home, and Shillow (network.rs, shillow.rs).
    pub network: Option<Network>,
    pub shillow: Option<Shillow>,
    pub bank: Option<Bank>,
    pub empire: Option<empire::Empire>,
    /// Silk Alley (alley.rs).
    pub alley: Option<Alley>,
    /// The Assassination Market (hits.rs).
    pub hits: Option<Hits>,
    /// His respect and the ranks (ranks.rs).
    pub ranks: Option<Ranks>,
    /// The Help app (help.rs).
    pub help: Option<Help>,
    /// The Settings app (tunes.rs).
    pub tunes: Option<Tunes>,
    /// The Crew app's texts (chat.rs).
    pub chat: Option<Chat>,
    pub title: String,
    pub back: bool,
    pub rows: Vec<Row>,
    pub chosen: Option<usize>,
    pub picture: Option<PathBuf>,
    /// A second picture, drawn under the rows (a home's inside).
    pub picture2: Option<PathBuf>,
    /// The picture's caption when the file cannot be read.
    pub no_picture: Option<String>,
    pub notice: Option<String>,
    /// The notice reports a refusal: a marked border (its text says why).
    pub notice_refused: bool,
    pub footer: Option<String>,
    /// The player's money, at the right of the header.
    pub money: Option<String>,
    /// Only the app's icon, in the home screen's empty place
    /// ([`HOME_SLOT`]) with a "Y" badge: the title's home screen around it.
    pub home_icon: bool,
    /// Current row-major native slot. The unregistered icon uses HOME_SLOT.
    pub home_slot: Option<u8>,
    /// The home screen is Lucia's phone's, whose icons are taller
    /// ([`home_icon`]).
    pub lucia: bool,
    /// The icon is the chosen one: the title's white ring around it, its
    /// name in the label at the bottom, and the last app's ring taken away
    /// (from a clean picture of the screen, `super::clean`).
    pub home_selected: bool,
    /// While our icon is the chosen one: the title's slot whose ring is
    /// taken away (0..14 row by row; the title's cursor stays there).
    pub ring_off: Option<u8>,
    /// No "Y" mark on the icon (the d-pad reaches it).
    pub no_badge: bool,
    /// The ring around the chosen icon is the title's own (the shop is a
    /// real app in its grid): only the label is ours.
    pub game_ring: bool,
    /// The PandaMart badge before the header's title.
    pub title_mark: bool,
    /// Only a strip at the top of the screen ([`BANNER_UNITS`] tall, over
    /// the title's header): the title's own page stays below it.
    pub banner: bool,
    /// The small line under the title ("Listing 3 of 9 · Homes").
    pub kicker: Option<String>,
    /// What the back mark goes back to, beside it ("Homes"); none: the mark alone.
    pub back_to: Option<String>,
}

/// The screen's width in units: every length below is in these (320 makes
/// the text as large as the title's own apps' on the phone, run 221).
const UNITS: f32 = 320.0;

/// The banner's height in units.
pub const BANNER_UNITS: f32 = 70.0;

/// The home screen's empty place (row 4, column 3 of its 4 x 4 grid) on a
/// 512 x 1024 screen: centre and radius of an app icon there, measured on
/// run 220's dump of the home screen (look220 frame-8081-303): icons 80 px
/// across, columns at x 100 / 206 / 310 / 416, rows at y 372 / 490 / 606 /
/// 724.
#[cfg(test)]
pub const HOME_SLOT: (f32, f32, f32) = (310.0, 724.0, 40.0);
/// The "Y" badge on the icon: centre offset and radius.
const BADGE_AT: (f32, f32, f32) = (30.0, -30.0, 14.0);
/// The label under the grid that names the chosen app (run 220's dump: a
/// pill centred at 254, 882): the strip drawn anew with our app's name.
pub const LABEL_BOX: [u32; 4] = [80, 844, 432, 922];
/// The app's name in the label.
pub const APP_NAME: &str = "VC Network";

/// The app's round badge (network.rs `mark`). Drawn
/// straight into RGBA `px` (w x h) at centre (cx, cy), radii (rx, ry), 4 x 4
/// samples a pixel, over what is there.
fn badge(px: &mut [[u8; 4]], w: u32, h: u32, (cx, cy): (f32, f32), (rx, ry): (f32, f32)) {
    // One sample in badge units (the badge is the unit circle): its colour,
    // or none outside the badge.
    let shade = |u: f32, v: f32| (u * u + v * v <= 1.0).then(|| network::mark(u, v));
    const S: usize = 4;
    let (x0, x1) = ((cx - rx - 1.0).floor().max(0.0) as u32, ((cx + rx + 1.0).ceil() as u32).min(w.saturating_sub(1)));
    let (y0, y1) = ((cy - ry - 1.0).floor().max(0.0) as u32, ((cy + ry + 1.0).ceil() as u32).min(h.saturating_sub(1)));
    for y in y0..=y1 {
        for x in x0..=x1 {
            let (mut acc, mut n) = ([0f32; 3], 0usize);
            for sy in 0..S {
                for sx in 0..S {
                    let fx = x as f32 + (sx as f32 + 0.5) / S as f32;
                    let fy = y as f32 + (sy as f32 + 0.5) / S as f32;
                    if let Some(c) = shade((fx - cx) / rx, (fy - cy) / ry) {
                        (0..3).for_each(|i| acc[i] += c[i]);
                        n += 1;
                    }
                }
            }
            if n == 0 {
                continue;
            }
            let cover = n as f32 / (S * S) as f32;
            let p = &mut px[(y * w + x) as usize];
            // Straight alpha for the native phone picture. The existing
            // opaque on-screen badge is composited over the page below.
            if p[3] == 0 {
                *p = [0, 0, 0, (255.0 * cover).round() as u8];
                for i in 0..3 {
                    p[i] = (acc[i] / n as f32).round() as u8;
                }
                continue;
            }
            for i in 0..3 {
                let ours = acc[i] / n as f32;
                p[i] = (ours * cover + f32::from(p[i]) * (1.0 - cover)).round() as u8;
            }
        }
    }
}

/// The same badge as the standalone grid, with transparent corners for VISE.
pub fn panda_icon_png() -> &'static [u8] {
    static PNG: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();
    PNG.get_or_init(|| {
        const SIDE: u32 = 128;
        let r = SIDE as f32 / 2.0;
        let mut px = vec![[0; 4]; (SIDE * SIDE) as usize];
        badge(&mut px, SIDE, SIDE, (r, r), (r, r));
        super::png::encode(SIDE, SIDE, &px, true)
    })
}

/// The centre of the title's home-screen slot `slot` (row by row, four to
/// a row) on a 512 x 1024 screen: on Lucia's phone the rows are lower.
pub fn slot_centre(slot: u8, lucia: bool) -> (f32, f32) {
    const COLUMNS: [f32; 4] = [100.0, 206.0, 310.0, 416.0];
    const ROWS: [f32; 4] = [372.0, 490.0, 606.0, 724.0];
    const LUCIA_ROWS: [f32; 4] = [379.0, 497.5, 616.0, 734.0];
    let rows = if lucia { LUCIA_ROWS } else { ROWS };
    (COLUMNS[usize::from(slot % 4)], rows[usize::from(slot / 4).min(3)])
}

/// The icon's centre and its radii across and down: the title draws round
/// icons taller than wide.
fn home_icon(page: &Page, scale: f32) -> (f32, f32, f32, f32) {
    slot_circle(page.home_slot.unwrap_or(14), page, scale)
}

fn slot_circle(slot: u8, page: &Page, scale: f32) -> (f32, f32, f32, f32) {
    let (x, y) = slot_centre(slot, page.lucia);
    // (Jason's phone: the player's screenshot of 2026-12-22, the title's
    // icons 76 x 86 about a line 1.5 lower, its ring the same.)
    let (down, rx, ry) = if page.lucia { (0.0, 39.0, 43.0) } else { (1.5, 39.0, 43.5) };
    (x * scale, (y + down) * scale, rx * scale, ry * scale)
}

#[test]
fn native_panda_icon_follows_the_actual_free_slot() {
    let mut tile = Page { home_icon: true, home_slot: Some(14), no_badge: true, ..Page::default() };
    assert_eq!(home_icon(&tile, 1.0), (HOME_SLOT.0, HOME_SLOT.1 + 1.5, 39.0, 43.5));
    tile.home_slot = Some(15);
    assert_eq!(home_icon(&tile, 1.0), (416.0, 725.5, 39.0, 43.5));
    assert!(region(&tile, 512, 1024).iter().all(|rect| rect[0] > 350 && rect[2] <= 512));
    // Lucia's phone: the whole of the title's taller icon is covered.
    (tile.home_slot, tile.lucia) = (Some(12), true);
    let boxes = region(&tile, 512, 1024);
    assert_eq!((boxes[0][1], boxes[boxes.len() - 1][3]), (691, 777));
    assert_eq!((boxes.iter().map(|b| b[0]).min(), boxes.iter().map(|b| b[2]).max()), (Some(61), Some(139)));
}

/// The other app's icon on its tile, smoothed, over what is there.
fn paint_guest(px: &mut [[u8; 4]], w: u32, h: u32, page: &Page) {
    let (Some(icon), Some(slot)) = (&page.guest_icon, page.guest_slot) else { return };
    let side = icon.side as usize;
    if side == 0 || icon.rgba.len() != side * side {
        return;
    }
    let (cx, cy, rx, ry) = slot_circle(slot, page, w as f32 / 512.0);
    const S: usize = 3;
    for y in (cy - ry).floor().max(0.0) as u32..((cy + ry).ceil() as u32).min(h) {
        for x in (cx - rx).floor().max(0.0) as u32..((cx + rx).ceil() as u32).min(w) {
            let (mut sum, mut n) = ([0f32; 3], 0f32);
            for k in 0..S * S {
                let u = (x as f32 + ((k % S) as f32 + 0.5) / S as f32 - cx) / rx;
                let v = (y as f32 + ((k / S) as f32 + 0.5) / S as f32 - cy) / ry;
                if u * u + v * v > 1.0 {
                    continue;
                }
                let at = |t: f32| (((t + 1.0) / 2.0 * side as f32) as usize).min(side - 1);
                let p = icon.rgba[at(v) * side + at(u)];
                for i in 0..3 {
                    sum[i] += f32::from(p[i]);
                }
                n += 1.0;
            }
            if n > 0.0 {
                let cover = n / (S * S) as f32;
                let p = &mut px[(y * w + x) as usize];
                for i in 0..3 {
                    p[i] = (sum[i] / n * cover + f32::from(p[i]) * (1.0 - cover)).round() as u8;
                }
                p[3] = 255;
            }
        }
    }
}

#[test]
fn a_guest_tile_shows_beside_ours_and_only_there() {
    let icon = std::sync::Arc::new(GuestIcon { name: "Guest".into(), side: 2, rgba: vec![[200, 10, 20, 255]; 4] });
    let mut tile = Page { home_icon: true, home_slot: Some(14), no_badge: true, game_ring: true, ..Page::default() };
    let ours = region(&tile, 512, 1024);
    tile.guest_icon = Some(icon);
    tile.guest_slot = Some(15);
    let both = region(&tile, 512, 1024);
    assert_eq!(both[..ours.len()], ours[..]);
    assert!(both.len() > ours.len() && both[ours.len()..].iter().all(|b| b[0] >= 376 && b[2] <= 456));
    assert_eq!(draw(&tile, 512, 1024)[724 * 512 + 416], [200, 10, 20, 255]);
    tile.guest_selected = true;
    let label = LABEL_BOX;
    assert!(region(&tile, 512, 1024).contains(&label));
}

/// The ring's room around a slot's icon: from just outside the icon to
/// just outside the ring (run 220: the ring reads white 44-46 px out).
const RING_FROM: f32 = 41.0;
const RING_TO: f32 = 50.0;

/// The parts of a `width` x `height` screen the page covers, as boxes
/// (x0, y0, x1, y1): the whole screen, the banner's strip, or for the
/// home-screen icon one box per pixel row of the icon's circle and its
/// badge's (the title's wallpaper shows around them).
pub fn region(page: &Page, width: u32, height: u32) -> Vec<[u32; 4]> {
    if page.banner {
        let (y0, y1) = banner_rows(width, height);
        return vec![[0, y0, width, y1]];
    }
    if !page.home_icon {
        return vec![[0, 0, width, height]];
    }
    let s = width as f32 / 512.0;
    let (cx, cy, mut rx, mut ry) = home_icon(page, s);
    let mut boxes = Vec::new();
    if page.home_selected || page.guest_selected {
        // The ring's room, the last app's place and the label.
        if !page.game_ring {
            rx += 8.0 * s;
            ry += 8.0 * s;
        }
        let sc = |b: [u32; 4]| {
            let v = b.map(|v| (v as f32 * s) as u32);
            [v[0].min(width), v[1].min(height), v[2].min(width), v[3].min(height)]
        };
        if let Some(slot) = page.ring_off {
            let (x, y) = slot_centre(slot, page.lucia);
            let m = RING_TO + 2.0;
            boxes.push(sc([(x - m) as u32, (y - m) as u32, (x + m) as u32, (y + m) as u32]));
        }
        boxes.push(sc(LABEL_BOX));
    }
    let (bx, by, br) = if page.no_badge { (cx, cy, 0.0) } else { (cx + BADGE_AT.0 * s, cy + BADGE_AT.1 * s, BADGE_AT.2 * s) };
    let top = (by - br).min(cy - ry).floor().max(0.0) as u32;
    let bottom = ((cy + ry).ceil() as u32).min(height);
    for y in top..bottom {
        let fy = y as f32 + 0.5;
        let mut span: Option<(f32, f32)> = None;
        for (x, yc, across, down) in [(cx, cy, rx, ry), (bx, by, br, br)] {
            let dy = (fy - yc).abs();
            if dy < down {
                let dx = across * (1.0 - (dy / down).powi(2)).sqrt();
                span = Some(match span {
                    Some((a, b)) => (a.min(x - dx), b.max(x + dx)),
                    None => (x - dx, x + dx),
                });
            }
        }
        if let Some((a, b)) = span {
            let (x0, x1) = (a.round().max(0.0) as u32, (b.round() as u32).min(width));
            if x1 > x0 {
                boxes.push([x0, y, x1, y + 1]);
            }
        }
    }
    if let (Some(_), Some(slot)) = (&page.guest_icon, page.guest_slot) {
        let (cx, cy, rx, ry) = slot_circle(slot, page, s);
        for y in (cy - ry).floor().max(0.0) as u32..((cy + ry).ceil() as u32).min(height) {
            let dy = (y as f32 + 0.5 - cy).abs();
            if dy < ry {
                let dx = rx * (1.0 - (dy / ry).powi(2)).sqrt();
                let (x0, x1) = ((cx - dx).round().max(0.0) as u32, ((cx + dx).round() as u32).min(width));
                if x1 > x0 {
                    boxes.push([x0, y, x1, y + 1]);
                }
            }
        }
    }
    boxes
}

/// The rows of a `width` x `height` screen the banner covers: the top,
/// where the title's apps have their header (a banner at the bottom hid
/// the vehicle list's last, chosen row: run 222).
pub fn banner_rows(width: u32, height: u32) -> (u32, u32) {
    let h = ((BANNER_UNITS * width as f32 / UNITS).round() as u32).min(height);
    (0, h)
}

// The "sunset" look (the player's choice, 2026-12-23): a deep purple page
// with no head bar, small cards, pink into orange for what is chosen.
/// The page from top to bottom ([`Canvas::sky`]).
const SKY: [u32; 3] = [0x2b1553, 0x180f31, 0x0d0a1c];
/// Behind the app's name under the title's dark grid.
const STRIP: u32 = 0x0b0c0f;
/// What is chosen, left to right.
const GLOW: [u32; 2] = [0xff5d8f, 0xff9d5c];
/// Text on the glow.
const ON_GLOW: u32 = 0x2a0a18;
const WHITE: u32 = 0xffffff;
/// Prices.
const PRICE: u32 = 0xffc58a;
/// Sales lines.
const SOFT: u32 = 0xddd5f0;
/// Labels, second lines, the footer.
const DIM: u32 = 0xb6a9d6;
/// A list row's card, the chosen one's, and buttons and chips not chosen.
const CARD: u32 = 0x281b4a;
const CARD_ON: u32 = 0x40296a;
const TILE: u32 = 0x35275c;
const LINE: u32 = 0x3b2f5c;
/// "Yours".
const MINE: u32 = 0x9fe8ff;
/// A notice that went well, and one that did not.
const GREEN: u32 = 0x1b6e3c;
const RED: u32 = 0xb3261e;
const SANS: &str = "Segoe UI";
/// The page's side margin, the header's lines (units).
const MARGIN: f32 = 14.0;
const HEAD_Y: f32 = 9.0;
const TITLE_Y: f32 = 26.0;
const TITLE_SIZE: f32 = 22.0;
const HEAD_H: f32 = 60.0;
/// The photo of one thing, from the top of the screen.
const HERO_H: f32 = 212.0;
/// The panda mark before the first page's title: its centre and radius (units).
const MARK: (f32, f32, f32) = (MARGIN + 13.0, TITLE_Y + 16.5, 12.0);

/// The page drawn at `width` x `height`: RGBA rows top to bottom.
pub fn draw(page: &Page, width: u32, height: u32) -> Vec<[u8; 4]> {
    draw_on(page, width, height, None)
}

/// As [`draw`], over `base` (RGBA rows of the same size) where the page
/// leaves the picture as it is (the home-screen icon's surroundings).
pub fn draw_on(page: &Page, width: u32, height: u32, base: Option<&[[u8; 4]]>) -> Vec<[u8; 4]> {
    if let Some(desk) = &page.desk {
        return desk::draw(page, desk, width, height);
    }
    if let Some(raw) = page.raw.as_ref().filter(|r| r.len() == (width * height) as usize) {
        return raw.to_vec();
    }
    let mut c = Canvas::new(width, height);
    if let Some(base) = base.filter(|b| b.len() == (width * height) as usize) {
        c.fill_from(base);
    }
    c.based = base.is_some();
    c.paint(page);
    let mut px = c.pixels();
    let s = width as f32 / 512.0;
    if page.home_icon {
        let (x, y, rx, ry) = home_icon(page, s);
        badge(&mut px, width, height, (x, y), (rx, ry));
        paint_guest(&mut px, width, height, page);
    } else if page.title_mark && !page.banner {
        // Before the serif title (units of UNITS across).
        let u = width as f32 / UNITS;
        badge(&mut px, width, height, (MARK.0 * u, MARK.1 * u), (MARK.2 * u, MARK.2 * u));
    }
    // The title's ring taken off the slot its cursor stays on: each pixel
    // of the ring's room becomes the picture's pixel just outside it on the
    // same line from the centre (the wallpaper; a ring in an older picture
    // does not reach that far).
    if let (true, Some(slot), Some(base)) = (page.home_icon && page.home_selected, page.ring_off, base.filter(|b| b.len() == (width * height) as usize)) {
        let s = width as f32 / 512.0;
        let (cx, cy) = slot_centre(slot, page.lucia);
        let (cx, cy) = (cx * s, cy * s);
        let (r0, r1) = (RING_FROM * s, RING_TO * s);
        let take = (RING_TO + 1.5) * s;
        let (x0, x1) = ((cx - r1).floor().max(0.0) as u32, ((cx + r1).ceil() as u32).min(width - 1));
        let (y0, y1) = ((cy - r1).floor().max(0.0) as u32, ((cy + r1).ceil() as u32).min(height - 1));
        for y in y0..=y1 {
            for x in x0..=x1 {
                let (dx, dy) = (x as f32 + 0.5 - cx, y as f32 + 0.5 - cy);
                let d = (dx * dx + dy * dy).sqrt();
                if d < r0 || d > r1 || d == 0.0 {
                    continue;
                }
                let (sx, sy) = ((cx + dx / d * take) as i64, (cy + dy / d * take) as i64);
                if sx >= 0 && sy >= 0 && (sx as u32) < width && (sy as u32) < height {
                    // Only what is whiter than the wallpaper there (the ring
                    // and its soft edge; an app's red notice dot stays).
                    let wall = base[(sy as u32 * width + sx as u32) as usize];
                    let here = px[(y * width + x) as usize];
                    let low = |p: [u8; 4]| p[0].min(p[1]).min(p[2]);
                    if low(here) > low(wall).saturating_add(14) {
                        px[(y * width + x) as usize] = wall;
                    }
                }
            }
        }
    }
    px
}

/// The picture (32-bit, top-down) the page is drawn into.
struct Canvas {
    surface: Surface,
    lang: larp_i18n::Lang,
    w: i32,
    h: i32,
    /// Pixels per unit.
    u: f32,
    /// The picture began as a given one (the home screen).
    based: bool,
    /// How far text may shrink to fit before an ellipsis (a share).
    shrink: f32,
    /// Some list row of this page has a photo: every list row keeps its
    /// room and its height, so the names line up (one without a photo shows
    /// no box, only the room).
    indent: bool,
    /// The page lists kinds of things, not things: small photos.
    small: bool,
    /// The rows drawn into: nothing above .0 or from .1 down (the page's
    /// scrolled part, under the title and over the footer).
    clip: (i32, i32),
}

/// `a` going over into `b`, by `t` (0..1).
fn mix(a: u32, b: u32, t: f32) -> u32 {
    let part = |shift: u32| {
        let (a, b) = (((a >> shift) & 0xff) as f32, ((b >> shift) & 0xff) as f32);
        ((a + (b - a) * t.clamp(0.0, 1.0)).round() as u32) << shift
    };
    part(16) | part(8) | part(0)
}

impl Canvas {
    fn new(width: u32, height: u32) -> Canvas {
        let (w, h) = (width.max(1) as i32, height.max(1) as i32);
        Canvas { surface: Surface::new(w, h), lang: larp_i18n::current(), w, h, u: w as f32 / UNITS, based: false, shrink: 0.78, indent: false, small: false, clip: (0, h) }
    }

    /// The bitmap takes `base`'s pixels (RGBA, w x h).
    fn fill_from(&mut self, base: &[[u8; 4]]) {
        for (i, p) in base.iter().enumerate() {
            let (x, y) = ((i as i32) % self.w, (i as i32) / self.w);
            if let Some(q) = self.at(x, y) {
                q.copy_from_slice(&[p[2], p[1], p[0], 255]);
            }
        }
    }

    fn px(&self, units: f32) -> i32 {
        (units * self.u).round() as i32
    }

    /// The BGRA bytes of pixel (x, y).
    fn at(&mut self, x: i32, y: i32) -> Option<&mut [u8]> {
        if x < 0 || y < self.clip.0 || x >= self.w || y >= self.h || y >= self.clip.1 {
            return None;
        }
        let i = ((y * self.w + x) * 4) as usize;
        self.surface.bytes().get_mut(i..i + 4)
    }

    /// `rgb` laid over pixel (x, y) by `cover` (0..1).
    fn blend(&mut self, x: i32, y: i32, rgb: u32, cover: f32) {
        if cover <= 0.0 {
            return;
        }
        let c = cover.min(1.0);
        if let Some(p) = self.at(x, y) {
            let src = [(rgb & 0xff) as f32, ((rgb >> 8) & 0xff) as f32, ((rgb >> 16) & 0xff) as f32];
            for k in 0..3 {
                p[k] = (f32::from(p[k]) * (1.0 - c) + src[k] * c).round() as u8;
            }
            p[3] = 255;
        }
    }

    /// A rectangle with corners of radius `r` (pixels), smoothed.
    fn round_rect(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, r: f32, rgb: u32) {
        let r = r.min((x1 - x0) as f32 / 2.0).min((y1 - y0) as f32 / 2.0).max(0.0);
        // Square corners: every pixel whole. (The smoothing below gives a
        // corner-less box only half its colour: run 1091, the green bars,
        // the background and the notice box all at half strength.)
        self.laid([x0, y0, x1, y1], r, rgb, 1.0);
    }

    /// `rgb` over a box with corners of radius `r` (pixels; under 1 they are
    /// square), seen through by `cover`: whole rows at once, pixel by pixel
    /// only at the corners.
    fn laid(&mut self, [x0, y0, x1, y1]: [i32; 4], r: f32, rgb: u32, cover: f32) {
        let side = if r < 1.0 { 0 } else { r.ceil() as i32 + 1 };
        for y in y0.max(self.clip.0).max(0)..y1.min(self.h).min(self.clip.1) {
            let fy = y as f32 + 0.5;
            let dy = fy - fy.clamp(y0 as f32 + r, y1 as f32 - r);
            if r < 1.0 || dy == 0.0 && x1 - x0 > 2 {
                self.span(y, x0, x1, rgb, cover);
                continue;
            }
            let (left, right) = ((x0 + side).min(x1), (x1 - side).max(x0 + side).min(x1));
            for x in (x0..left).chain(right..x1) {
                let fx = x as f32 + 0.5;
                let d = (fx - fx.clamp(x0 as f32 + r, x1 as f32 - r)).hypot(dy);
                self.blend(x, y, rgb, cover * (r - d + 0.5).clamp(0.0, 1.0));
            }
            self.span(y, left, right, rgb, cover * (r - dy.abs() + 0.5).clamp(0.0, 1.0));
        }
    }

    /// `rgb` over row `y` from `x0` to before `x1`, by `cover`.
    fn span(&mut self, y: i32, x0: i32, x1: i32, rgb: u32, cover: f32) {
        let (x0, x1) = (x0.max(0), x1.min(self.w));
        let c = (cover.clamp(0.0, 1.0) * 256.0).round() as u32;
        if x0 >= x1 || c == 0 || y < self.clip.0.max(0) || y >= self.h.min(self.clip.1) {
            return;
        }
        let (from, to) = (((y * self.w + x0) * 4) as usize, ((y * self.w + x1) * 4) as usize);
        let Some(row) = self.surface.bytes().get_mut(from..to) else { return };
        let row = row.as_chunks_mut::<4>().0;
        let of = [rgb & 0xff, rgb >> 8 & 0xff, rgb >> 16 & 0xff];
        if c == 256 {
            row.fill([of[0] as u8, of[1] as u8, of[2] as u8, 255]);
            return;
        }
        let add = of.map(|v| v * c + 128);
        for p in row {
            *p = [((u32::from(p[0]) * (256 - c) + add[0]) >> 8) as u8, ((u32::from(p[1]) * (256 - c) + add[1]) >> 8) as u8, ((u32::from(p[2]) * (256 - c) + add[2]) >> 8) as u8, 255];
        }
    }

    /// The page's colour at row `y`.
    fn sky(&self, y: i32) -> u32 {
        let t = (y as f32 / self.h as f32).clamp(0.0, 1.0);
        if t < 0.45 { mix(SKY[0], SKY[1], t / 0.45) } else { mix(SKY[1], SKY[2], (t - 0.45) / 0.55) }
    }

    /// Rows `y0`..`y1` of the page's own colour.
    fn paint_sky(&mut self, y0: i32, y1: i32) {
        for y in y0.max(0)..y1.min(self.h) {
            let rgb = self.sky(y);
            for x in 0..self.w {
                self.blend(x, y, rgb, 1.0);
            }
        }
    }

    /// A rounded box in the glow, pink at its left into orange at its right.
    fn glow(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, r: f32) {
        let r = r.min((x1 - x0) as f32 / 2.0).min((y1 - y0) as f32 / 2.0).max(0.0);
        for x in x0.max(0)..x1.min(self.w) {
            let rgb = mix(GLOW[0], GLOW[1], (x - x0) as f32 / (x1 - x0).max(1) as f32);
            for y in y0.max(0)..y1.min(self.h) {
                let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
                let cx = fx.clamp(x0 as f32 + r, x1 as f32 - r);
                let cy = fy.clamp(y0 as f32 + r, y1 as f32 - r);
                let d = ((fx - cx).powi(2) + (fy - cy).powi(2)).sqrt();
                self.blend(x, y, rgb, if r < 1.0 { 1.0 } else { r - d + 0.5 });
            }
        }
    }

    /// A ring of `t` pixels along the edge of a rounded rectangle.
    fn round_ring(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, r: f32, t: f32, rgb: u32) {
        for y in y0.max(0)..y1.min(self.h) {
            for x in x0.max(0)..x1.min(self.w) {
                let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
                let cx = fx.clamp(x0 as f32 + r, x1 as f32 - r);
                let cy = fy.clamp(y0 as f32 + r, y1 as f32 - r);
                let d = ((fx - cx).powi(2) + (fy - cy).powi(2)).sqrt();
                // Inside the outer edge and outside the inner one.
                let outer = r - d + 0.5;
                let inner = d - (r - t) + 0.5;
                self.blend(x, y, rgb, outer.min(inner).min(1.0));
            }
        }
    }

    fn circle(&mut self, cx: f32, cy: f32, r: f32, rgb: u32) {
        let (x0, x1) = ((cx - r - 1.0) as i32, (cx + r + 1.0) as i32);
        let (y0, y1) = ((cy - r - 1.0) as i32, (cy + r + 1.0) as i32);
        for y in y0..=y1 {
            for x in x0..=x1 {
                let d = ((x as f32 + 0.5 - cx).powi(2) + (y as f32 + 0.5 - cy).powi(2)).sqrt();
                self.blend(x, y, rgb, r - d + 0.5);
            }
        }
    }

    fn font(&self, units: f32, weight: i32, face: &str) -> Font {
        let face = if self.lang.unspaced() && face == SANS {
            self.lang.faces(false).first().copied().unwrap_or(face)
        } else {
            face
        };
        Font::new(self.px(units), weight, face)
    }

    // Both row sizing and painting use the same font and pixel width.
    fn wrap_px(&self, text: &str, width: i32, face: &str, units: f32) -> Vec<String> {
        let font = self.font(units, 400, face);
        larp_i18n::wrap(text, width.max(1), &|s| self.measure(&font, s))
    }

    /// The width of `text` in pixels with `font`.
    fn measure(&self, font: &Font, text: &str) -> i32 {
        self.surface.measure(font, text)
    }

    /// `text` with its top left at (x, y), cut with an ellipsis to `max`
    /// pixels wide. `align`: 0 left, 1 centred on x, 2 right-aligned to x.
    fn text(&mut self, x: i32, y: i32, units: f32, weight: i32, face: &str, rgb: u32, text: &str, max: i32, align: u8) {
        if text.is_empty() {
            return;
        }
        // Smaller (down to 78 %, not under 10 units) before cutting with an
        // ellipsis.
        let least = (units * self.shrink).max(10.0);
        let mut units = units;
        let mut font = self.font(units, weight, face);
        while self.measure(&font, text) > max && units - 0.5 >= least {
            units -= 0.5;
            font = self.font(units, weight, face);
        }
        let mut shown = text.to_owned();
        while self.measure(&font, &shown) > max && shown.chars().count() > 1 {
            shown.pop();
            while shown.ends_with(' ') {
                shown.pop();
            }
            if !shown.ends_with('\u{2026}') {
                shown.pop();
                shown.push('\u{2026}');
            }
        }
        let width = self.measure(&font, &shown);
        let x = match align {
            1 => x - width / 2,
            2 => x - width,
            _ => x,
        };
        // (Cut at the scrolled part's edges.)
        self.surface.text(&font, x, y, rgb, &shown, [0, self.clip.0, self.w, self.clip.1]);
    }

    /// The picture at `path` scaled to cover the box, its corners rounded.
    fn picture(&mut self, path: &std::path::Path, x0: i32, y0: i32, x1: i32, y1: i32, r: f32) -> bool {
        let (bw, bh) = ((x1 - x0).max(1) as u32, (y1 - y0).max(1) as u32);
        let Some(img) = scaled(path, bw, bh) else { return false };
        self.paint_photo(&img,x0,y0,x1,y1,r);
        true
    }

    fn paint_photo(&mut self, img: &super::png::Image, x0:i32,y0:i32,x1:i32,y1:i32,r:f32) {
        let bw=img.width;
        for y in y0.max(0)..y1.min(self.h) {
            for x in x0.max(0)..x1.min(self.w) {
                let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
                let cx = fx.clamp(x0 as f32 + r, x1 as f32 - r);
                let cy = fy.clamp(y0 as f32 + r, y1 as f32 - r);
                // (Square corners: whole, as in `round_rect`; photos were drawn
                // at half strength before, run 1091.)
                let cover = if r < 1.0 { 1.0 } else { r - ((fx - cx).powi(2) + (fy - cy).powi(2)).sqrt() + 0.5 };
                let p = img.pixels[((y - y0) as u32 * bw + (x - x0) as u32) as usize];
                self.blend(x, y, u32::from(p[0]) << 16 | u32::from(p[1]) << 8 | u32::from(p[2]), cover);
            }
        }
    }

    fn paint(&mut self, page: &Page) {
        let (w, h) = (self.w, self.h);
        if let Some(view) = &page.alarm {
            return alarm::paint(self, view);
        }
        if let Some(view) = &page.quit {
            return quit::paint(self, view);
        }
        if let Some(view) = &page.network {
            return network::paint(self, view);
        }
        if let Some(view) = &page.chat {
            return chat::paint(self, view);
        }
        if let Some(view) = &page.alley {
            return alley::paint(self, view);
        }
        if let Some(view) = &page.hits {
            return hits::paint(self, view);
        }
        if let Some(view) = &page.ranks {
            return ranks::paint(self, view);
        }
        if let Some(view) = &page.help {
            return help::paint(self, view);
        }
        if let Some(view) = &page.tunes {
            return tunes::paint(self, view);
        }
        if let Some(view) = &page.empire {
            return empire::paint(self, view);
        }
        if let Some(view) = &page.bank {
            return bank::paint(self, view);
        }
        if let Some(view) = &page.shillow {
            return shillow::paint(self, view);
        }
        if page.home_icon {
            // The icon as the title's: a round badge with a symbol; the
            // "Y" badge where the title puts its red notice dots. Only the
            // circles are copied (`region`), so what is drawn around them
            // does not show.
            let s = w as f32 / 512.0;
            let (cx, cy, r, _) = home_icon(page, s);
            if !self.based {
                self.round_rect(0, 0, w, h, 0.0, STRIP);
            }
            if page.home_selected || page.guest_selected {
                let name = page.guest_icon.as_ref().filter(|_| page.guest_selected).map_or(APP_NAME, |i| i.name.as_str());
                // The title's ring: white, a few pixels out (the title's
                // own when the shop is in its grid).
                if !page.game_ring {
                    self.round_ring((cx - r - 7.0 * s) as i32, (cy - r - 7.0 * s) as i32, (cx + r + 7.0 * s) as i32, (cy + r + 7.0 * s) as i32, r + 7.0 * s, 3.0 * s, 0xf6f6f6);
                }
                // The label: a dark pill with the app's name.
                let font = self.font(14.0, 400, "Segoe UI");
                let tw = self.measure(&font, name);
                let (lx, ly) = (254.0 * s, 882.0 * s);
                // (A little larger than the title's own, which lies under it.)
                let (pw, ph) = (tw as f32 + 46.0 * s, 42.0 * s);
                let (x0, y0, x1, y1) = ((lx - pw / 2.0) as i32, (ly - ph / 2.0) as i32, (lx + pw / 2.0) as i32, (ly + ph / 2.0) as i32);
                self.round_rect(x0, y0, x1, y1, ph / 2.0, 0x2c3036);
                self.round_ring(x0, y0, x1, y1, ph / 2.0, 1.5 * s, 0x6a6f78);
                self.text(lx as i32, (ly - 12.0 * s) as i32, 14.0, 400, "Segoe UI", 0xf0f0f0, name, (pw as i32).max(10), 1);
            }
            // (The badge itself: `panda`, after GDI.)
            if !page.no_badge {
                let (bx, by, br) = (cx + BADGE_AT.0 * s, cy + BADGE_AT.1 * s, BADGE_AT.2 * s);
                self.circle(bx, by, br, 0xf2c230);
                self.text(bx as i32, (by - 10.0 * s) as i32, 13.0, 700, "Segoe UI Semibold", 0x1a1a1a, "Y", (2.0 * br) as i32, 1);
            }
            return;
        }
        if page.banner {
            let (y0, y1) = banner_rows(w as u32, h as u32);
            let (y0, y1) = (y0 as i32, y1 as i32);
            self.paint_sky(y0, y1);
            let margin = self.px(12.0);
            if let Some(row) = page.rows.first() {
                self.row(row, false, margin, y0 + self.px(8.0), w - margin, y1 - self.px(8.0));
            }
            return;
        }
        self.paint_sky(0, h);
        let margin = self.px(MARGIN);
        let y = self.px(HEAD_H);
        // Under the title the page scrolls as one: the photo (or the line
        // saying there is none), the rows and the inside photo. It moves so
        // the chosen row is in view with a little of the next one; what goes
        // on past an edge fades there. (Run 1091: whole rows skipped hid a
        // long text and the rows under the chosen button with no sign.)
        // One thing's own page: its photo from the very top, the header over it
        // (until the page scrolls: then the header has its bar as elsewhere).
        let top = y;
        // (A clear gap over the footer: run 1092, a faded row ran into it.)
        let bottom = h - self.px(if page.footer.is_some() { 38.0 } else { 8.0 });
        let room = bottom - top;
        let ph = (w as f32 * 0.5625) as i32;
        let hero = self.px(HERO_H);
        let photo = page.picture.as_ref().filter(|p| scaled(p, w as u32, hero as u32).is_some());
        let big = photo.is_some() || page.no_picture.is_some();
        let lead = if big { hero - top + self.px(6.0) } else { self.px(4.0) };
        self.indent = page.rows.iter().any(|r| r.kind == RowKind::Item && (r.thumb.is_some() || r.face.is_some()));
        self.small = page.rows.iter().any(|r| r.more);
        let heights: Vec<i32> = page.rows.iter().map(|r| self.row_height(r, w - 2 * margin)).collect();
        let rows_h: i32 = heights.iter().sum();
        // The inside photo under the rows: in view when it fits, else when the
        // last button is chosen (the page scrolls to its end).
        let inside = page.picture2.as_ref().filter(|p| scaled(p, w as u32, ph as u32).is_some());
        let last_button = page.rows.iter().rposition(|r| r.kind == RowKind::Button);
        let content = lead + rows_h + inside.map_or(0, |_| self.px(8.0) + ph);
        let mut off = 0;
        if content > room {
            if let Some(c) = page.chosen.filter(|&c| c < page.rows.len()) {
                let row_top = lead + heights[..c].iter().sum::<i32>();
                let after = heights.get(c + 1).map_or(0, |v| (v / 2).min(self.px(30.0)));
                off = (row_top + heights[c] + after - room).clamp(0, content - room).min(row_top);
                if inside.is_some() && Some(c) == last_button {
                    off = content - room;
                }
                // A list starts at a whole row (no cut photo under the title,
                // run 1092); a text may start part way.
                let mut at = lead;
                for (i, rh) in heights.iter().enumerate() {
                    if off > at && off < at + rh {
                        if page.rows[i].kind == RowKind::Item {
                            off = (at + rh).min(row_top);
                        }
                        break;
                    }
                    at += rh;
                }
            }
        }
        let mut y = top - off;
        if big {
            self.clip = (0, bottom);
            let from = y - top;
            match photo {
                Some(path) => { self.picture(path, 0, from, w, from + hero, 0.0); }
                None => {
                    // The photo's place, plain, saying there is none.
                    self.round_rect(0, from, w, from + hero, 0.0, CARD);
                    if let Some(none) = &page.no_picture {
                        self.text(w / 2, from + hero / 2 - self.px(10.0), 14.0, 400, SANS, DIM, none, w - 2 * margin, 1);
                    }
                }
            }
            // Darker under the header, and into the page at its foot.
            let (above, foot) = (self.px(70.0), self.px(92.0));
            for k in 0..above {
                for x in 0..w {
                    self.blend(x, from + k, SKY[2], 0.72 * (1.0 - k as f32 / above as f32));
                }
            }
            for k in 0..foot {
                let at = from + hero - foot + k;
                let (rgb, cover) = (self.sky(at), ((k + 1) as f32 / foot as f32).powf(0.8));
                for x in 0..w {
                    self.blend(x, at, rgb, cover);
                }
            }
            if off == 0 {
                self.shrink = 0.6;
                self.text(margin, from + hero - self.px(40.0), 27.0, 700, SANS, WHITE, &page.title, w - 2 * margin, 0);
                self.shrink = 0.78;
            }
            self.clip = (0, h);
        }
        self.header(page, margin, big && off == 0);
        self.clip = (top, bottom);
        y += lead;
        for (i, row) in page.rows.iter().enumerate() {
            let rh = heights[i];
            if y + rh > top && y < bottom {
                self.row(row, page.chosen == Some(i), margin, y, w - margin, y + rh);
            }
            y += rh;
        }
        // The second photo (a home's inside) under the rows.
        if let Some(path) = inside {
            let y0 = y + self.px(8.0);
            if self.picture(path, 0, y0, w, y0 + ph, 0.0) {
                let inside = larp_i18n::tr("Inside");
                let font = self.font(12.5, 600, SANS);
                let tw = self.measure(&font, &inside);
                self.round_rect(margin, y0 + self.px(8.0), margin + tw + self.px(16.0), y0 + self.px(29.0), self.px(6.0) as f32, CARD);
                self.text(margin + self.px(8.0), y0 + self.px(9.0), 12.5, 600, SANS, 0xffffff, &inside, w / 2, 0);
            }
        }
        // The fades: above when scrolled, below when more follows.
        let fade = self.px(20.0).max(1);
        if off > 0 {
            for k in 0..fade {
                let rgb = self.sky(top + k);
                for x in 0..w {
                    self.blend(x, top + k, rgb, 1.0 - k as f32 / fade as f32);
                }
            }
        }
        if top - off + content > bottom {
            for k in 0..fade {
                let rgb = self.sky(bottom - 1 - k);
                for x in 0..w {
                    self.blend(x, bottom - 1 - k, rgb, 1.0 - k as f32 / fade as f32);
                }
            }
        }
        self.clip = (0, h);
        if let Some(footer) = &page.footer {
            // One line, 13 units: smaller is hard to read on the tilted phone.
            self.round_rect(0, h - self.px(36.0), w, h - self.px(36.0) + self.px(1.0).max(1), 0.0, LINE);
            self.text(w / 2, h - self.px(29.0), 13.0, 400, SANS, DIM, footer, w - 2 * margin, 1);
        }
        if let Some(notice) = &page.notice {
            // A card over the top of the page: green, or red for a refusal.
            let (x0, x1) = (self.px(8.0), w - self.px(8.0));
            let lines = self.wrap_px(notice, x1 - x0 - self.px(28.0), SANS, 14.0);
            let nh = self.px(20.0 + 19.0 * lines.len().min(4) as f32);
            let y0 = self.px(HEAD_H + 7.0);
            self.round_rect(x0 - 2, y0 - 2, x1 + 2, y0 + nh + 2, self.px(12.0) as f32, SKY[2]);
            self.round_rect(x0, y0, x1, y0 + nh, self.px(11.0) as f32, if page.notice_refused { RED } else { GREEN });
            for (n, line) in lines.iter().take(4).enumerate() {
                self.text(x0 + self.px(14.0), y0 + self.px(9.0 + 19.0 * n as f32), 14.0, 600, SANS, 0xffffff, line, x1 - x0 - self.px(28.0), 0);
            }
        }
    }

    /// The first lines: where Back goes and the line about the page, the
    /// title, the bank's balance on the right. `bare`: over a photo, which
    /// has the title at its foot.
    fn header(&mut self, page: &Page, margin: i32, bare: bool) {
        let w = self.w;
        if !bare {
            self.paint_sky(0, self.px(HEAD_H));
        }
        let small = if bare { WHITE } else { DIM };
        let mut free = w - margin;
        let mut first = w - margin;
        if let Some(m) = &page.money {
            let font = self.font(17.0, 700, SANS);
            let mw = self.measure(&font, m);
            let label = larp_i18n::tr("Your bank");
            let font = self.font(12.0, 400, SANS);
            first -= self.measure(&font, &label) + self.px(12.0);
            self.text(w - margin, self.px(HEAD_Y + 1.0), 12.0, 400, SANS, small, &label, self.px(90.0), 2);
            self.text(w - margin, self.px(TITLE_Y + 3.0), 17.0, 700, SANS, WHITE, m, mw + 4, 2);
            free -= mw + self.px(12.0);
        }
        let mut line = String::new();
        if page.back {
            line.push('\u{2039}');
            if let Some(to) = &page.back_to {
                line.push_str("  ");
                line.push_str(to);
            }
        }
        if let Some(k) = &page.kicker {
            if !line.is_empty() {
                line.push_str("  \u{b7}  ");
            }
            // (Not the same name twice: "Cars . Listing 3 of 84 . Cars".)
            let tail = page.back_to.as_ref().map(|to| format!(" \u{b7} {to}")).unwrap_or_default();
            line.push_str(k.strip_suffix(tail.as_str()).unwrap_or(k));
        }
        self.text(margin, self.px(HEAD_Y), 13.0, 400, SANS, small, &line, first - margin, 0);
        if !bare {
            let title_x = if page.title_mark { self.px(MARK.0 + MARK.2 + 8.0) } else { margin };
            // (A long name gets smaller, to 60 %, before it is cut.)
            self.shrink = 0.6;
            self.text(title_x, self.px(TITLE_Y), TITLE_SIZE, 700, SANS, WHITE, &page.title, free - title_x, 0);
            self.shrink = 0.78;
        }
    }

    fn hairline(&mut self, x0: i32, x1: i32, y: i32) {
        self.round_rect(x0, y, x1, y + self.px(1.0).max(1), 0.0, LINE);
    }

    fn row_height(&self, row: &Row, width: i32) -> i32 {
        match row.kind {
            RowKind::Header => self.px(26.0),
            RowKind::Chips => self.px(42.0),
            RowKind::Note => {
                let aside = if row.face.is_some() { self.px(FACE + 12.0) } else { 0 };
                let lines = self.wrap_px(row.detail.as_deref().unwrap_or(""), width - aside, SANS, 14.5).len().max(1) as f32;
                let text = 14.0 + 19.0 * lines + if row.label.is_empty() { 0.0 } else { 24.0 };
                self.px(if row.face.is_some() { text.max(FACE + 16.0) } else { text })
            }
            RowKind::Button if row.detail.is_some() => {
                let lines = self.wrap_px(row.detail.as_deref().unwrap_or(""), width - 2 * self.px(14.0), SANS, 13.0).len() as f32;
                self.px(26.0 + 24.0 + 18.0 * lines)
            }
            RowKind::Button => self.px(54.0),
            RowKind::Bar => self.px(46.0),
            RowKind::State => self.px(38.0),
            RowKind::Item if row.thumb.is_some() && !self.small => self.px(58.0),
            RowKind::Item if row.thumb.is_some() || row.detail.is_some() || self.small => self.px(52.0),
            RowKind::Item => self.px(44.0),
        }
    }

    /// Money and counts right-aligned at `right`, the label's room left of it.
    fn value_right(&mut self, right: i32, ty: i32, size: f32, weight: i32, rgb: u32, value: &str) -> i32 {
        let font = self.font(size, weight, SANS);
        let vw = self.measure(&font, value);
        self.text(right, ty, size, weight, SANS, rgb, value, vw + 4, 2);
        right - vw - self.px(10.0)
    }

    fn row(&mut self, row: &Row, chosen: bool, x0: i32, y0: i32, x1: i32, y1: i32) {
        match row.kind {
            RowKind::Header => {
                self.text(x0, y0 + self.px(8.0), 12.5, 600, SANS, DIM, &row.label, x1 - x0, 0);
                return;
            }
            RowKind::Chips => {
                let (cy0, cy1) = (y0 + self.px(6.0), y1 - self.px(6.0));
                let mut x = x0;
                for (i, name) in row.label.split('\n').enumerate() {
                    let font = self.font(13.5, 600, SANS);
                    let cw = self.measure(&font, name) + self.px(20.0);
                    let on = i == row.fill as usize;
                    if on && chosen {
                        let g = self.px(2.0);
                        self.round_rect(x - g, cy0 - g, x + cw + g, cy1 + g, self.px(18.0) as f32, WHITE);
                    }
                    let r = self.px(15.0) as f32;
                    if on { self.glow(x, cy0, x + cw, cy1, r) } else { self.round_rect(x, cy0, x + cw, cy1, r, TILE) }
                    self.text(x + cw / 2, cy0 + self.px(5.5), 13.5, 600, SANS, if on { ON_GLOW } else { WHITE }, name, cw, 1);
                    x += cw + self.px(7.0);
                }
                return;
            }
            RowKind::State | RowKind::Bar => {
                let bar = row.kind == RowKind::Bar;
                let ty = y0 + self.px(6.0);
                let right = match &row.value {
                    Some(v) => self.value_right(x1, ty, 14.5, 600, WHITE, v),
                    None => x1,
                };
                self.text(x0, ty, 14.5, 400, SANS, DIM, &row.label, (right - x0).max(self.px(40.0)), 0);
                if bar {
                    let (by0, by1) = (y0 + self.px(30.0), y0 + self.px(37.0));
                    self.round_rect(x0, by0, x1, by1, self.px(3.5) as f32, LINE);
                    let fx = x0 + ((x1 - x0) as f32 * row.fill.clamp(0.0, 1.0)).round() as i32;
                    if fx > x0 {
                        self.glow(x0, by0, fx.max(x0 + self.px(7.0)), by1, self.px(3.5) as f32);
                    }
                } else {
                    self.hairline(x0, x1, y1 - self.px(5.0));
                }
                return;
            }
            RowKind::Note => {
                let mut ty = y0 + self.px(6.0);
                let x0 = match row.face.and_then(network::picture) {
                    Some(p) => {
                        let u = self.u;
                        self.icon(p, x0 as f32 / u, (y0 + self.px(8.0)) as f32 / u, FACE);
                        x0 + self.px(FACE + 12.0)
                    }
                    None => x0,
                };
                if !row.label.is_empty() {
                    self.text(x0, ty, 12.5, 600, SANS, DIM, &row.label, x1 - x0, 0);
                    ty += self.px(24.0);
                }
                for line in self.wrap_px(row.detail.as_deref().unwrap_or(""), x1 - x0, SANS, 14.5) {
                    self.text(x0, ty, 14.5, 400, SANS, SOFT, &line, x1 - x0, 0);
                    ty += self.px(19.0);
                }
                return;
            }
            RowKind::Button => {
                // An action: a card; the chosen one in the glow (one that does
                // nothing now only gets its edge).
                let (bx0, by0, bx1, by1) = (x0, y0 + self.px(5.0), x1, y1 - self.px(5.0));
                let r = self.px(13.0) as f32;
                if chosen {
                    self.glow(bx0, by0, bx1, by1, r);
                }
                let lit = chosen && !row.disabled;
                if !lit {
                    let g = if chosen { self.px(2.0) } else { 0 };
                    self.round_rect(bx0 + g, by0 + g, bx1 - g, by1 - g, r - g as f32, TILE);
                }
                let (fg, sub, price) = if lit { (ON_GLOW, ON_GLOW, ON_GLOW) } else { (if row.disabled { DIM } else { WHITE }, DIM, PRICE) };
                let pad = self.px(14.0);
                let ty = if row.detail.is_some() { by0 + self.px(7.0) } else { (by0 + by1) / 2 - self.px(12.0) };
                let right = match &row.value {
                    Some(v) => self.value_right(bx1 - pad, ty, 17.0, 700, price, v),
                    None => bx1 - pad,
                };
                self.text(bx0 + pad, ty, 17.0, 600, SANS, fg, &row.label, (right - bx0 - pad).max(self.px(40.0)), 0);
                if let Some(detail) = &row.detail {
                    let mut ly = by0 + self.px(31.0);
                    for line in self.wrap_px(detail, bx1 - bx0 - 2 * pad, SANS, 13.0) {
                        self.text(bx0 + pad, ly, 13.0, 400, SANS, sub, &line, bx1 - bx0 - 2 * pad, 0);
                        ly += self.px(18.0);
                    }
                }
                return;
            }
            RowKind::Item => {}
        }
        // A list row: a small card with its photo at the left, the name, and
        // under it the price (or at the right, for a row without a photo or
        // with a third line). The chosen one has a glowing edge.
        let (cx0, cy0, cx1, cy1) = (x0 - self.px(4.0), y0 + self.px(2.0), x1 + self.px(4.0), y1 - self.px(2.0));
        let r = self.px(12.0) as f32;
        if chosen {
            self.glow(cx0, cy0, cx1, cy1, r);
            let g = self.px(2.0);
            self.round_rect(cx0 + g, cy0 + g, cx1 - g, cy1 - g, r - g as f32, CARD_ON);
        } else {
            self.round_rect(cx0, cy0, cx1, cy1, r, CARD);
        }
        let (name, sub, price) = (if row.disabled && !chosen { DIM } else { WHITE }, if chosen { SOFT } else { DIM }, PRICE);
        let x1 = x1 - self.px(8.0);
        let mut tx = x0 + self.px(1.0);
        let ph = y1 - y0 - 2 * self.px(6.0);
        let pw = ph * 5 / 3;
        if let Some(path) = &row.thumb {
            let (py, r) = (y0 + self.px(6.0), self.px(8.0) as f32);
            self.round_rect(tx, py, tx + pw, py + ph, r, TILE);
            self.picture(path, tx, py, tx + pw, py + ph, r);
            tx += pw + self.px(11.0);
        } else if let Some(p) = row.face.and_then(network::picture) {
            let u = self.u;
            self.icon(p, (tx + (pw - ph) / 2) as f32 / u, (y0 + self.px(6.0)) as f32 / u, ph as f32 / u);
            tx += pw + self.px(11.0);
        } else if self.indent && row.more {
            // No photo: a plain tile with a mark or the name's first letter.
            let py = y0 + self.px(6.0);
            self.round_rect(tx, py, tx + pw, py + ph, self.px(8.0) as f32, TILE);
            let mark = row.icon.or_else(|| row.label.chars().next()).map_or(String::new(), String::from);
            self.text(tx + pw / 2, py + ph / 2 - self.px(14.0), 20.0, 700, SANS, sub, &mark, pw, 1);
            tx += pw + self.px(11.0);
        } else {
            tx += self.px(8.0);
        }
        let wide = row.thumb.is_some() && !self.small && !(row.detail.is_some() && (row.value.is_some() || row.tag.is_some()));
        let max = (x1 - tx).max(self.px(40.0));
        self.shrink = 0.66;
        if wide {
            // Two lines, centred on the photo's height.
            let ty = (y0 + y1) / 2 - self.px(21.0);
            self.text(tx, ty, 15.5, 600, SANS, name, &row.label, max, 0);
            let ty = ty + self.px(20.0);
            if let Some(v) = &row.value {
                self.text(tx, ty, 16.0, 700, SANS, price, v, max, 0);
            } else if let Some(tag) = &row.tag {
                self.text(tx, ty, 15.0, 600, SANS, MINE, tag, max, 0);
            } else if let Some(d) = &row.detail {
                self.text(tx, ty, 13.0, 400, SANS, sub, d, max, 0);
            }
            self.shrink = 0.78;
            return;
        }
        let ty = if row.detail.is_some() { (y0 + y1) / 2 - self.px(21.0) } else { (y0 + y1) / 2 - self.px(12.0) };
        let mut right = x1;
        if let Some(value) = &row.value {
            right = self.value_right(x1, ty + self.px(1.5), 15.0, 600, if row.more { DIM } else { PRICE }, value);
        }
        if let Some(tag) = &row.tag {
            right = self.value_right(right, ty + self.px(1.5), 14.0, 600, MINE, tag);
        }
        self.text(tx, ty, 16.0, 600, SANS, name, &row.label, (right - tx).max(self.px(40.0)), 0);
        self.shrink = 0.78;
        if let Some(detail) = &row.detail {
            self.text(tx, (y0 + y1) / 2 + self.px(1.0), 13.0, 400, SANS, sub, detail, max, 0);
        }
    }

    /// The picture as RGBA, every pixel opaque.
    fn pixels(&mut self) -> Vec<[u8; 4]> {
        self.surface.flush();
        let n = (self.w * self.h) as usize;
        let mut out: Vec<[u8; 4]> = self.surface.bytes().chunks_exact(4).map(|p| [p[2], p[1], p[0], 255]).collect();
        out.resize(n, [0, 0, 0, 255]);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Writes RGBA pixels as an RGB PNG (for looking at a page by eye).
    fn write_png(path: &std::path::Path, w: u32, h: u32, px: &[[u8; 4]]) {
        std::fs::write(path, super::super::png::encode(w, h, px, false)).unwrap();
    }

    #[test]
    fn browsing_past_four_hundred_photos_keeps_recent_visible_sizes() {
        let mut cache = PhotoCache::default();
        let key = |id| (PathBuf::from(format!("{id}")), 105, 61);
        let large = (PathBuf::from("0"), 480, 270);
        let visible = std::sync::Arc::new(super::super::png::Image { width: 1, height: 1, pixels: vec![[0; 3]] });
        cache.put(key(0), Some(visible.clone()));
        for id in 1..400 { cache.put(key(id), None); }
        assert!(cache.get(&key(0)).unwrap().is_some());
        cache.put(large.clone(), None);
        cache.put(large.clone(), None);
        cache.put(key(400), None);
        assert_eq!(cache.entries.len(), PhotoCache::LIMIT);
        assert!(std::sync::Arc::ptr_eq(&cache.get(&key(0)).unwrap().unwrap(), &visible));
        assert!(cache.get(&key(1)).is_none() && cache.get(&key(2)).is_none());
        assert!(matches!(cache.get(&large), Some(None)));
        assert!(matches!(cache.get(&key(3)), Some(None)));
    }

    #[test]
    fn native_badge_is_a_transparent_rgba_png() {
        let png = panda_icon_png();
        assert_eq!(png[25], 6);
        let image = super::super::png::decode(png).unwrap();
        assert_eq!((image.width, image.height), (128, 128));
        // White letters; violet above them, orange below.
        assert_eq!(image.pixels[64 * 128 + 62], [255; 3]);
        let ([r, _, b], [r2, g2, b2]) = (image.pixels[8 * 128 + 50], image.pixels[118 * 128 + 70]);
        assert!(b > r && r2 > g2 && g2 > b2);
        let mut pixels = [[0; 4]; 16 * 16];
        badge(&mut pixels, 16, 16, (8.0, 8.0), (8.0, 8.0));
        assert_eq!(pixels[0][3], 0);
        assert_eq!(pixels[8 * 16 + 8][3], 255);
        assert!(pixels.iter().any(|p| (1..255).contains(&p[3])));
        if let Some(dir) = std::env::var_os("LARP_PHONE_PAGE_OUT") {
            std::fs::write(std::path::PathBuf::from(dir).join("pandamart-icon.png"), png).unwrap();
        }
    }

    /// `LARP_PHONE_PAGE_OUT=<folder>`: the page kinds
    /// (a long page scrolled, a page with no photo, a notice) drawn flat.
    #[test]
    fn broker_pages() {
        let Some(out) = std::env::var_os("LARP_PHONE_PAGE_OUT") else { return };
        let out = std::path::PathBuf::from(out);
        let pictures = std::env::var_os("LARP_SHOP_PICTURES").map(std::path::PathBuf::from).unwrap_or_default();
        let about = "A yacht for the client who finds islands confining. Choose a place on this page and she is moored there for you, with her crew aboard and her decks set. When she is stopped you can walk her top deck. A long text, so that the page has to scroll past the fold on the phone's own screen, twice over.";
        let mut rows = vec![Row { detail: Some(about.into()), ..Row::of(RowKind::Note, None, "") }];
        rows.push(Row { value: Some("Yours".into()), ..Row::of(RowKind::State, None, "Status") });
        rows.push(Row::of(RowKind::Button, None, "Go aboard"));
        for d in ["Sail south of Fisher Island", "Sail to the open sea", "Sail east of Fisher Island", "Sail to Dalton Island", "Sail to the Keys", "Sail to Port Vice City harbour"] {
            rows.push(Row::of(RowKind::Button, None, d));
        }
        rows.push(Row { value: Some("$400,000".into()), ..Row::of(RowKind::Button, None, "Buy owner's terrace") });
        let ship = Page {
            title: "Yacht".into(),
            back: true,
            back_to: Some("Boats".into()),
            kicker: Some("Listing 2 of 8 \u{b7} Boats".into()),
            money: Some("$974,478,359".into()),
            footer: Some("VC Network Private Clients. Discretion is included in the price.".into()),
            picture: Some(pictures.join("vehicles").join("207709b7.png")),
            chosen: Some(2),
            rows: rows.clone(),
            ..Page::default()
        };
        for (name, chosen) in [("ship-top", 2), ("ship-mid", 5), ("ship-end", rows.len() - 1)] {
            let px = draw(&Page { chosen: Some(chosen), ..ship.clone() }, 512, 1024);
            write_png(&out.join(format!("broker-{name}.png")), 512, 1024, &px);
        }
        let sub = Page {
            title: "Submersible".into(),
            back: true,
            back_to: Some("Boats".into()),
            kicker: Some("Listing 7 of 8 \u{b7} Boats".into()),
            money: Some("$974,478,359".into()),
            footer: Some("VC Network Private Clients. Discretion is included in the price.".into()),
            no_picture: Some("No photograph on file.".into()),
            chosen: Some(1),
            rows: vec![
                Row { detail: Some("The sea keeps no records. Neither do we. A boat. It parks in a free spot in one of your garages and shows in My Vehicles at once.".into()), ..Row::of(RowKind::Note, None, "") },
                Row { value: Some("$5,250,000".into()), ..Row::of(RowKind::Button, None, "Buy") },
            ],
            notice: Some("Not enough money. You are $25,865,316 short.".into()),
            notice_refused: true,
            ..Page::default()
        };
        let px = draw(&sub, 512, 1024);
        write_png(&out.join("broker-nophoto-refused.png"), 512, 1024, &px);
        // A tab with one group: its photo and the tab's line.
        let tab = Page {
            title: "VC Network".into(),
            title_mark: true,
            back: true,
            back_to: Some("Phone".into()),
            kicker: Some("Private Clients".into()),
            money: Some("$976,846,268".into()),
            footer: Some("VC Network Private Clients. Discretion is included in the price.".into()),
            picture: Some(pictures.join("buildings").join("5c9c70e7.png")),
            chosen: Some(0),
            rows: vec![
                Row { detail: Some("7 listed. Every one of them legitimate.".into()), more: true, thumb: Some(pictures.join("buildings").join("5c9c70e7.png")), ..Row::item(None, "Businesses") },
                Row { detail: Some("Premises with steady takings. Hold Y at the door of one you own to collect them. Owning one opens the Drugs tab.".into()), ..Row::of(RowKind::Note, None, "") },
            ],
            ..Page::default()
        };
        let px = draw(&tab, 512, 1024);
        write_png(&out.join("broker-tab-one-group.png"), 512, 1024, &px);
        // A home with its inside photo, the last button chosen.
        let home = Page {
            title: "Watson Bay House".into(),
            back: true,
            back_to: Some("Homes".into()),
            kicker: Some("Listing 9 of 9 \u{b7} Homes".into()),
            money: Some("$976,846,268".into()),
            footer: Some("VC Network Private Clients. Discretion is included in the price.".into()),
            picture: Some(pictures.join("buildings").join("85e736e9.png")),
            picture2: Some(pictures.join("buildings").join("85e736e9-inside.png")),
            chosen: Some(3),
            rows: vec![
                Row { detail: Some("A quiet street. It stays quiet. A home with its own map blip. Hold Y at its door to go in. This home is yours.".into()), ..Row::of(RowKind::Note, None, "") },
                Row { value: Some("Unavailable for comment".into()), ..Row::of(RowKind::State, None, "Previous owner") },
                Row { value: Some("2 of 3 installed".into()), ..Row::of(RowKind::Button, None, "Customize") },
            ],
            ..Page::default()
        };
        let px = draw(&home, 512, 1024);
        write_png(&out.join("broker-home-inside.png"), 512, 1024, &px);
    }

    /// `LARP_PHONE_PAGE_OUT=<folder>`: the market with the surplus auctions.
    #[test]
    fn surplus_pages() {
        let Some(out) = std::env::var_os("LARP_PHONE_PAGE_OUT").map(std::path::PathBuf::from) else { return };
        let dir = std::env::var_os("LARP_SHOP_PICTURES").map(std::path::PathBuf::from).unwrap_or_default().join("vehicles");
        let base = Page { back: true, money: Some("$80,255".into()), ..Page::default() };
        let group = |n: &str, c: &str| Row { value: Some(c.into()), more: true, ..Row::item(None, n) };
        let market = Page { title: "Market".into(), chosen: Some(4), rows: [("My Vehicles", "12"), ("Cars", "88"), ("Motorcycles & bicycles", "16"), ("Trucks, vans & service", "24"), ("Surplus State Vehicle Auctions", "10"), ("Boats", "16"), ("Helicopters", "5"), ("Planes", "6")].map(|(n, c)| group(n, c)).into(), ..base.clone() };
        write_png(&out.join("surplus-1.png"), 512, 1024, &draw(&market, 512, 1024));
        let lot = |n: &str, p: &str, d: &str, k: &str| Row { value: Some(format!("{p} \u{b7} {d}")), thumb: Some(dir.join(format!("{k}.png"))), ..Row::item(None, n) };
        let (up, no) = ("Up now", "Tomorrow");
        let lots = Page { title: "Surplus State Vehicle Auctions".into(), back_to: Some("Market".into()), chosen: Some(2), rows: vec![Row { ..Row::of(RowKind::Chips, None, "A to Z\nCheapest\nCan afford") }, lot("Brute Police Riot", "$300,000", no, "bc658dd9"), lot("Hauners APC", "$2,000,000", up, "94ed63a4"), lot("Hauners Cargobob", "$12,000,000", up, "f3f52084"), lot("Hauners Ridgway", "$160,000", "Outbid", "efd24926"), lot("Hauners Rhino Tank", "$10,000,000", "In 2 days", "5082e933"), lot("Mammoth Patriot '92", "$18,000", up, "a2e8ff9e")], ..base.clone() };
        write_png(&out.join("surplus-2.png"), 512, 1024, &draw(&lots, 512, 1024));
        let fact = |a: &str, b: &str| Row { value: Some(b.into()), ..Row::of(RowKind::State, None, a) };
        let apc = Page { title: "APC".into(), back_to: Some("Auctions".into()), picture: Some(dir.join("94ed63a4.png")), chosen: Some(5), rows: vec![Row { detail: Some("State of Leonida surplus. Sold as is, no returns. The game's garage can't hold this one, so VC Network keeps it for you. Press Bring it to me and it comes to the nearest road.".into()), ..Row::of(RowKind::Note, None, "") }, fact("Worth about", "$4,900,000"), fact("Highest bid", "$2,250,000"), fact("Bidder", "a war museum"), fact("Time left", "38 seconds"), Row { value: Some("$2,500,000".into()), ..Row::of(RowKind::Button, None, "Bid") }, Row { value: Some("$4,900,000".into()), ..Row::of(RowKind::Button, None, "Buy now") }], ..base };
        write_png(&out.join("surplus-3.png"), 512, 1024, &draw(&apc, 512, 1024));
    }

    /// `LARP_PHONE_PAGE_OUT=<folder>`: the Garage app (2026-12-25).
    #[test]
    fn garage_pages() {
        let Some(out) = std::env::var_os("LARP_PHONE_PAGE_OUT").map(std::path::PathBuf::from) else { return };
        let dir = std::env::var_os("LARP_SHOP_PICTURES").map(std::path::PathBuf::from).unwrap_or_default().join("vehicles");
        let base = Page { back: true, money: Some("$80,004,900".into()), ..Page::default() };
        let car = |n: &str, p: &str, k: &str| Row { detail: Some(p.into()), more: true, thumb: Some(dir.join(format!("{k}.png"))).filter(|p| p.exists()), ..Row::item(None, n) };
        let kind = |n: &str, c: &str, k: &str| Row { value: Some(c.into()), more: true, thumb: Some(dir.join(format!("{k}.png"))).filter(|p| p.exists()), ..Row::item(None, n) };
        let kinds = Page { title: "Garage".into(), back_to: Some("VC Network".into()), kicker: Some("0 of 1 spots free".into()), chosen: Some(2), rows: vec![kind("All vehicles", "5", "94ed63a4"), kind("Trucks, vans & service", "1", "-"), kind("Military", "4", "94ed63a4"), kind("Aircraft", "1", "97f01789")], footer: Some("A  Open     B  Back".into()), ..base.clone() };
        write_png(&out.join("garage-1.png"), 512, 1024, &draw(&kinds, 512, 1024));
        let list = Page { title: "Military".into(), back_to: Some("Garage".into()), kicker: Some("2 of 4".into()), chosen: Some(1), rows: vec![car("APC", "Kept by VC Network", "94ed63a4"), car("P-996 LAZER", "Southpoint Airfield", "97f01789"), car("Police Riot", "McClane Garage", "bc658dd9"), car("Ridgway", "Kept by VC Network", "efd24926")], footer: Some("A  Look     B  Back".into()), ..base.clone() };
        write_png(&out.join("garage-2.png"), 512, 1024, &draw(&list, 512, 1024));
        let fact = |a: &str, b: &str| Row { value: Some(b.into()), ..Row::of(RowKind::State, None, a) };
        let one = Page { title: "Police Riot".into(), back_to: Some("Military".into()), picture: Some(dir.join("bc658dd9.png")), chosen: Some(3), rows: vec![Row { detail: Some("Scooter Bros opens with this one picked. Press Request there and a driver brings it.".into()), ..Row::of(RowKind::Note, None, "") }, fact("Parked at", "McClane Garage"), fact("Spot", "1"), Row::of(RowKind::Button, None, "Call it"), Row::of(RowKind::Button, None, "Sell it")], footer: Some("A  Choose     B  Back".into()), ..base };
        write_png(&out.join("garage-3.png"), 512, 1024, &draw(&one, 512, 1024));
    }

    /// `LARP_PHONE_PAGE_OUT=<folder>`: the apps that hold two (2026-12-24).
    #[test]
    fn merged_pages() {
        use super::AppIcon::*;
        let Some(out) = std::env::var_os("LARP_PHONE_PAGE_OUT").map(std::path::PathBuf::from) else { return };
        let dir = std::env::var_os("LARP_SHOP_PICTURES").map(std::path::PathBuf::from).unwrap_or_default().join("buildings");
        let s = String::from;
        let show = |n: &str, p: Page| write_png(&out.join(format!("merged-{n}.png")), 512, 1024, &draw(&p, 512, 1024));
        let apps = [(Shillow, "Shillow"), (Market, "Market"), (Garage, "Garage"), (Homes, "Homes & Storage"), (Business, "ZitBuySell"), (Underworld, "Underworld"), (Messages, "Messages"), (Weather, "Weather & Time"), (Bank, "Bank"), (super::AppIcon::Help, "Help"), (Casino, "Casino")];
        show("1", Page { network: Some(super::Network { cash: s("$80,255"), apps: apps.map(|(i, n)| (i, s(n))).into(), chosen: 2, badges: vec![(5, 1)], bar: Some((s("Save and quit"), false)), card: [s("Garage"), s(""), s("Every vehicle you own. Call one, or sell it")], hints: [s("A  Open"), s("B  Close")], ..super::Network::default() }), ..Page::default() });
        let row = |n: &str, v: &str, k: &str| Row { value: Some(v.into()).filter(|v: &String| !v.is_empty()), more: true, thumb: (!k.is_empty()).then(|| dir.join(format!("{k}.png"))), ..Row::item(None, n) };
        let base = Page { back: true, back_to: Some(s("VC Network")), money: Some(s("$80,255")), chosen: Some(0), ..Page::default() };
        show("2", Page { title: s("ZitBuySell"), rows: vec![row("My Business", "2", ""), row("Businesses for sale", "9", "")], ..base.clone() });
        show("3", Page { title: s("Underworld"), chosen: Some(3), rows: vec![row("Empire", "7", ""), row("Buyers", "1", ""), Row { face: Some(Lawyer), ..row("Grifter & Grifts", "2", "") }, Row { face: Some(Alley), ..row("Silk Alley", "1 message", "") }], ..base });
        let sky = [(WxNormal, "Normal"), (WxSunny, "Sunny"), (WxClear, "Clear"), (WxCloudy, "Cloudy"), (WxOvercast, "Overcast"), (WxFoggy, "Fog"), (WxRain, "Rain"), (WxStorm, "Storm"), (WxHurricane, "Hurricane"), (WxDynamic, "Dynamic"), (WxHaarp, "HAARP"), (Wait, "Wait")];
        show("4", Page { network: Some(super::Network { title: s("Weather & Time"), label: s("Right now"), cash: s("Sunny"), apps: sky.map(|(i, n)| (i, s(n))).into(), chosen: 11, card: [s("Wait"), s(""), s("Let time pass, no rest and no save")], hints: [s("A  Open"), s("B  Back")], ..super::Network::default() }), ..Page::default() });
    }

    /// `LARP_PHONE_PAGE_OUT=<folder>`: the network's home and Shillow.
    #[test]
    fn network_pages() {
        use super::{AppIcon::*, *};
        let s = String::from;
        let show = |name: &str, page: Page| {
            let px = draw(&page, 512, 1024);
            assert_eq!(px.len(), 512 * 1024);
            if let Some(dir) = std::env::var_os("LARP_PHONE_PAGE_OUT") {
                write_png(&std::path::PathBuf::from(dir).join(format!("vc-{name}.png")), 512, 1024, &px);
            }
        };
        let apps = [(Shillow, "Shillow"), (Market, "Market"), (Dock, "Dock Tease"), (Homes, "Homes"), (Mine, "My Business"), (Business, "ZitBuySell"), (Underworld, "Underworld"), (Crew, "Crew"), (Weather, "Weather"), (Bank, "Bank"), (Wait, "Wait"), (Casino, "Casino")];
        let l = |a: &str, b: &str, c: &str, d| (a.to_owned(), b.to_owned(), c.to_owned(), d);
        for on in [false, true] {
            let all = apps.iter().map(|x| (x.0, s(x.1))).chain([(Alley, s("Silk Alley")), (AppIcon::Help, s("Help"))]).collect();
            let card = if on { ["Save and quit", "", "Save the game and close it"] } else { ["Shillow", "$181,300", "Buy property, rent it, sell it"] }.map(s);
            show(if on { "quit-on" } else { "quit-off" }, Page { network: Some(Network { cash: s("$1,074,298"), apps: all, card, bar: Some((s("Save and quit"), on)), hints: [s("A  Open"), s("B  Close")], ..Network::default() }), ..Page::default() });
        }
        show("bank", Page { bank: Some(super::Bank { balance: s("$148,350"), cash: s("$1,044,797"), acts: [(s("Move all to BuckMe"), s("$148,350")), (s("Move some"), s("\u{25c4}  $10,000  \u{25ba}")), (s("Deposit"), s("\u{25c4}  $10,000  \u{25ba}"))], chosen: 2, off: [false; 3], log: vec![l("Rent", "Today", "+$1,840", true), l("Drug sale", "Today", "+$96,000", true), l("Moved to BuckMe", "Yesterday", "-$25,000", false), l("Business takings", "Yesterday", "+$900", true), l("Sold: Sultan", "3 days ago", "+$16,500", true)], hints: [s("A  Move the money"), s("B  Back")], notice: None }), ..Page::default() });
        let crew = |chosen, thread, bubbles: Vec<super::Bubble>, replies: &[&'static str]| Page { chat: Some(super::Chat {
            rows: [("Mandy", "42470004", "With you", "nobody shoots at my man but me", 0), ("Cal", "42470005", "Available", "bro i found a lizard", 1), ("Lucia", "lucia", "Blocked", "ill take care of ur car", 0)].map(|(n, p, st, last, unread)| super::ChatRow { name: s(n), photo: std::env::var_os("LARP_CHAT_PHOTOS").map(|d| std::path::PathBuf::from(d).join(format!("{p}.png"))), status: s(st), near: n == "Mandy", last: s(last), unread }).into(),
            chosen, thread, bubbles, replies: replies.iter().map(|&r| String::from(r)).collect(), reply: 0, hints: [s("A  Send"), s("B  Back")] }), ..Page::default() };
        let bub = |side, t: &'static str, sticker| super::Bubble { side, text: String::from(t), sticker };
        use super::Side;
        show("crew-list", crew(1, false, vec![], &[]));
        show("crew-mandy", crew(0, true, vec![bub(Side::Mine, "You busy babe?", None), bub(Side::Theirs, "always busy missing you. dinner date or shootout date?", Some(EmKiss)), bub(Side::Mine, "Shootout. Bring the gun", None), bub(Side::Theirs, "ooh my favorite kind of date. omw babe", Some(EmEyes)), bub(Side::Note, "Mandy joined you", None), bub(Side::Theirs, "nobody shoots at my man but me", Some(EmLips))], &["Wait here babe", "You're the best", "Head home babe"]));
        show("crew-cal", crew(1, true, vec![bub(Side::Theirs, "bro i found a lizard", Some(EmLaugh)), bub(Side::Mine, "Come hang out", None), bub(Side::Theirs, "say less. bringing beers", Some(EmBeer)), bub(Side::Theirs, "...", None)], &["Come hang out", "I need backup, bring a gun", "Yo you up?"]));
        show("crew-lucia", crew(2, true, vec![bub(Side::Mine, "its over lucia. im breaking up with you", None), bub(Side::Theirs, "excuse me??", None), bub(Side::Theirs, "over TEXT jason. TEXT", None), bub(Side::Theirs, "after i did TIME for you", None), bub(Side::Mine, "take care of yourself", None), bub(Side::Theirs, "ill take care of ur car. keys are in the canal btw", None), bub(Side::Note, "You blocked Lucia", None)], &[]));
        show("weather", Page { network: Some(Network {
            title: s("Weather"), label: s("Right now"), cash: s("Sunny"), apps: [(WxNormal, "Normal"), (WxSunny, "Sunny"), (WxClear, "Clear"), (WxCloudy, "Cloudy"), (WxOvercast, "Overcast"), (WxFoggy, "Fog"), (WxRain, "Rain"), (WxStorm, "Storm"), (WxHurricane, "Hurricane"), (WxDynamic, "Dynamic"), (WxHaarp, "HAARP")].map(|(i, n)| (i, n.into())).into(), chosen: 10,
            card: [s("HAARP"), s("$5,000,000"), s("Government surplus. Controls the weather")], change: None, hints: [s("A  Buy it"), s("B  Back")], notice: None, ..Network::default()
        }), ..Page::default() });
        show("lawyer", Page { title: s("Grifter & Grifts"), back: true, back_to: Some(s("Underworld")), money: Some(s("$80,255")), rows: vec![Row { value: Some(s("$5,000")), ..Row::item(None, "Clear wanted level") }, Row { value: Some(s("$25,000")), ..Row::item(None, "Police look away") }, Row { face: Some(Lawyer), detail: Some(s("Grifter & Grifts Law Firm. They know the law, and which cops don't care for it. Paid by the job. The price goes up with every star.")), ..Row::of(RowKind::Note, None, "") }], chosen: Some(0), ..Page::default() });
        show("underworld", Page { title: s("Underworld"), back: true, rows: vec![Row { value: Some(s("9")), more: true, ..Row::item(None, "Empire") }, Row { value: Some(s("3")), more: true, face: Some(Lawyer), ..Row::item(None, "Grifter & Grifts") }], chosen: Some(1), ..Page::default() });
        let topic = |(i, n, a): (super::AppIcon, &str, &str)| super::Topic { icon: i, name: n.into(), about: a.into() };
        let topics: Vec<_> = [(super::AppIcon::Help, "Start here", "The basics, in one minute"), (Shillow, "Shillow", "Buy, rent out and sell property"), (Market, "Market", "Buy and sell vehicles"), (Dock, "Dock Tease", "Call your boat to the water"), (Homes, "Homes", "Homes and garages you own"), (Business, "Businesses", "Daily money from what you own"), (Underworld, "Underworld", "Drug businesses and the buyer"), (Crew, "Crew", "Friends and bodyguards"), (Weather, "Weather", "Change it, or let it change"), (Bank, "Bank", "Where your money goes"), (Wait, "Wait", "Skip some hours"), (Casino, "Casino", "Slots, cards, horses")].map(topic).into();
        let help = |chosen, open| Page { help: Some(super::Help { topics: topics.clone(), chosen, open, hints: [s("A  Open"), s("B  Back")] }), ..Page::default() };
        let lesson = |icon, name: &str, about: &str, steps: &[&str], tip: &str, page| super::Lesson { icon, name: name.into(), about: about.into(), steps: steps.iter().map(|&x| x.into()).collect(), tip: tip.into(), page };
        show("help-1", help(0, None));
        show("help-2", help(0, Some(lesson(super::AppIcon::Help, "Start here", "The basics, in one minute", &["Everything you buy is paid from your Bank of Hialeah account.", "Start with a small business. It pays you every day by itself.", "Buy a home so you have a place to sleep and keep cars.", "Want faster money? Open Underworld."], "When you see \"Hold Y\" in the world, that's Y on a controller and F on a keyboard.", (0, 1)))));
        show("help-3", help(6, Some(lesson(Underworld, "Meth lab", "Cook it yourself, sell it yourself", &["Buy the Cottonmouth Meth Lab, then fill its supplies on the phone.", "Go to the camper and hold Y at the stove. It takes a minute.", "Take a Stash Bag at the stove and pick up the crystal outside.", "Drive to the buyer in Key Lento and hold Y at the garage door."], "Smoke can bring the cops. Kill the stove in time and you keep half the batch.", (1, 4)))));
        show("home-help", Page { network: Some(Network {
            cash: s("$80,255"), apps: apps.iter().map(|(i, n)| (*i, String::from(*n))).chain([(super::AppIcon::Alley, s("Silk Alley")), (super::AppIcon::Help, s("Help"))]).collect(), chosen: 13, badges: vec![(13, 2)], card: [s("Help"), String::new(), s("How everything here works")],
            change: None, hints: [s("A  Open"), s("B  Close")], notice: None, ..Network::default()
        }), ..Page::default() });
        show("home", Page { network: Some(Network {
            cash: s("$80,255"), apps: apps.map(|(i, n)| (i, n.into())).into(), chosen: 0, card: [s("Shillow"), s("$181,300"), s("Buy property, rent it, sell it")],
            change: Some((s("+11.2%"), true)), hints: [s("A  Open"), s("B  Close")], notice: None, ..Network::default()
        }), ..Page::default() });
        let own = |n: &str, st: &str, p: &str, w: &str, g: &str, tone| Holding { name: n.into(), state: st.into(), paid: p.into(), worth: w.into(), gain: g.into(), tone };
        let of = |tab, view, chosen, notice: Option<&str>| Page { shillow: Some(super::Shillow { cash: s("$80,255"), tab, view, chosen, hints: [s("A  Open"), s("LB RB  Homes, land"), s("B  Back")], notice: notice.map(Into::into) }), ..Page::default() };
        let rows = vec![own("Parlor Apartments", "Rented, 9 days left", "95,000", "108,300", "+14.0%", Tone::Good), own("Keys Roadside Lot", "Land", "40,000", "46,400", "+16.0%", Tone::Good), own("Dunk's Trailer", "Empty, 2 days", "28,000", "26,600", "-5.0%", Tone::Bad)];
        let full = |rows| ShillowView::Statement { worth: s("$181,300"), paid: s("Paid $163,000"), gain: s("Gain $18,300, +11.2%"), tone: Tone::Good, parts: [(0.6, s("Rented 60%")), (0.15, s("Empty 15%")), (0.25, s("Land 25%"))], rows, total: [s("163,000"), s("181,300"), s("+11.2%")], rent: s("$1,900 a day") };
        show("portfolio", of(Some(0), full(rows.clone()), 0, None));
        show("portfolio-many", of(Some(0), full(rows.iter().cycle().take(9).cloned().collect()), 7, None));
        show("portfolio-none", of(Some(0), full(vec![]), 0, None));
        let sale = |n: &str, l: &str, p: &str, c: &str, tone, sketch| Listing { name: n.into(), line: l.into(), price: p.into(), change: c.into(), tone, photo: None, sketch };
        show("homes", of(Some(1), ShillowView::Listings(vec![sale("Dunk's Trailer", "$560 a day", "$28,000", "Down 0.4%", Tone::Bad, Sketch::Trailer), sale("Southside House", "$1,240 a day", "$62,000", "Up 1.1%", Tone::Good, Sketch::House), sale("Beach Rose Apartments", "$4,200 a day", "$210,000", "Steady", Tone::Plain, Sketch::Flats), sale("Aichi Condominiums", "$6,800 a day", "$340,000", "Up 2%", Tone::Good, Sketch::Tower), sale("Keys Beach Plot", "The Keys", "$76,000", "Up 4%", Tone::Good, Sketch::Lot)]), 1, None));
        let f = |a: &str, b: &str, t| (a.to_owned(), b.to_owned(), t);
        show("property", of(None, ShillowView::Property { photo: None, sketch: Sketch::Flats, name: s("Parlor Apartments"), value: s("$108,300"), worth: vec![95., 96.2, 94.8, 97.9, 99.4, 98.1, 101., 103.6, 102.2, 105.7, 107.1, 108.3], tone: Tone::Good,
            facts: vec![f("You paid", "$95,000", Tone::Plain), f("Gain in value", "$13,300", Tone::Good), f("Rent collected", "$22,800", Tone::Good), f("Agent's fee if sold, 5%", "-$5,415", Tone::Bad), f("Total profit if sold today", "$30,685", Tone::Good)],
            buttons: vec![s("Keep it"), s("Sell for $102,885"), s("Mark on the map")] }, 0, Some("Setting the waypoint...")));
        show("dear", of(None, ShillowView::Property { photo: None, sketch: Sketch::House, name: s("Starfish Estate"), value: s("$35,412,300"), worth: vec![95., 96.2, 94.8, 97.9], tone: Tone::Good,
            facts: vec![f("You need", "$35,332,045 more", Tone::Bad), f("Made after", "Star Island", Tone::Plain), f("Today", "Up 0.4%", Tone::Good), f("Price a week ago", "$35,100,000", Tone::Plain), f("Rent", "$354,120 a day", Tone::Plain), f("Pays for itself in", "about 100 days", Tone::Plain)],
            buttons: vec![s("Keep looking"), s("Buy for $35,412,300"), s("Mark on the map")] }, 0, None));
        show("dear-list", of(Some(1), ShillowView::Listings([("Starfish Estate", "$354,120 a day", "$35,412,300"), ("Gellhorn Trailer", "$1,240 a day", "$62,000"), ("Keys Mobile Home", "$8,800 a day", "$440,000"), ("Vice Beach Lot", "Vice Beach", "$2,900,000")].map(|(n, l, p)| Listing { name: s(n), line: s(l), price: s(p), change: s("Up 0.4%"), tone: Tone::Good, photo: None, sketch: Sketch::House }).into()), 0, None));
        let icon = Page { home_icon: true, home_slot: Some(14), no_badge: true, ..Page::default() };
        show("icon", icon);
    }

    /// `LARP_PHONE_PAGE_OUT=<folder>`: the smuggler among the contacts.
    #[test]
    fn grouper_pages() {
        use super::{AppIcon::EmBeer, Bubble, Side, *};
        let s = String::from;
        let crew = |name: &str, thread, status: &'static str, last: &'static str, unread, bubbles: &[(Side, &'static str, Option<super::AppIcon>)], replies: &[&'static str]| {
            let rows = [("Pete", "pete", status, last, unread), ("Mandy", "42470004", "Available", "saw a car like yours", 0), ("Cal", "42470005", "Available", "bro i found a lizard", 0), ("Dunk", "dunk", "Available", "you wanna buy a boat motor", 1), ("Vicki", "vicki", "Available", "bored. do a crime with me", 0), ("Lucia", "lucia", "Blocked", "ill take care of ur car", 0)]
                .map(|(n, p, st, last, unread)| super::ChatRow { name: s(n), photo: std::env::var_os("LARP_CHAT_PHOTOS").map(|d| std::path::PathBuf::from(d).join(format!("{p}.png"))), status: s(st), near: false, last: s(last), unread });
            let page = Page { chat: Some(super::Chat { rows: rows.into(), chosen: 0, thread, bubbles: bubbles.iter().map(|b| Bubble { side: b.0, text: s(b.1), sticker: b.2 }).collect(), replies: replies.iter().map(|r| s(r)).collect(), reply: 0, hints: [s(if thread { "A  Send" } else { "A  Open" }), s("B  Back")] }), ..Page::default() };
            let px = draw(&page, 512, 1024);
            assert_eq!(px.len(), 512 * 1024);
            if let Some(dir) = std::env::var_os("LARP_PHONE_PAGE_OUT") {
                write_png(&std::path::PathBuf::from(dir).join(format!("vc-{name}.png")), 512, 1024, &px);
            }
        };
        use Side::{Mine, Note, Theirs};
        let friend = |file: &str, who: &'static str, photo: &str, bubbles: &[(Side, &'static str)], replies: &[&'static str]| {
            let row = super::ChatRow { name: s(who), photo: std::env::var_os("LARP_CHAT_PHOTOS").map(|d| std::path::PathBuf::from(d).join(format!("{photo}.png"))), status: s(if file == "lucia5" { "In the hospital" } else if who == "Lucia" { "Mad at you" } else { "With you" }), near: true, last: String::new(), unread: 0 };
            let page = Page { chat: Some(super::Chat { rows: vec![row].into(), chosen: 0, thread: true, bubbles: bubbles.iter().map(|b| Bubble { side: b.0, text: s(b.1), sticker: None }).collect(), replies: replies.iter().map(|r| s(r)).collect(), reply: 0, hints: [s("A  Send"), s("B  Back")] }), ..Page::default() };
            if let Some(dir) = std::env::var_os("LARP_PHONE_PAGE_OUT") {
                write_png(&std::path::PathBuf::from(dir).join(format!("vc-{file}.png")), 512, 1024, &draw(&page, 512, 1024));
            }
        };
        friend("mandy2", "Mandy", "42470004", &[(Theirs, "a pelican stole my sandwich. handle it"), (Mine, "Shootout. Bring the gun"), (Theirs, "canceling my nail appointment for this. you owe me"), (Note, "Mandy joined you"), (Theirs, "he said hi to me first. so technically he started it"), (Mine, "You're the best"), (Theirs, "screenshotted. framing it")], &["Wait here babe", "You're the best", "Head home babe"]);
        friend("cal2", "Cal", "42470005", &[(Theirs, "there is a gator in the pool. its chill"), (Mine, "Come hang out"), (Theirs, "already in the car bro. whose car is this"), (Note, "Cal joined you"), (Mine, "Wait here"), (Theirs, "bet. gonna practice my kickflip. no board")], &["Let's go", "You're a legend", "Head home bro"]);
        friend("dunk", "Dunk", "dunk", &[(Mine, "Dunk. You alive?"), (Theirs, "yeah man. in a bush. long story"), (Mine, "I need backup, bring a gun"), (Theirs, "i can bring the gun or the courage. not both"), (Note, "Dunk joined you"), (Theirs, "my mullet has a hole in it. MY MULLET")], &["Wait here", "You're alright, Dunk", "Head home Dunk", "You hungry?", "You vs a gator, who wins?"]);
        friend("vicki", "Vicki", "vicki", &[(Theirs, "dunk tried to pay me back in batteries"), (Mine, "I need backup, bring a gun"), (Theirs, "is it an ex. please let it be an ex"), (Note, "Vicki joined you"), (Theirs, "that was for every table that never tipped"), (Mine, "You're the coolest neighbor"), (Theirs, "who died. why are you being nice")], &["Wait here", "You're the coolest neighbor", "Go home Vicki"]);
        friend("lucia2", "Lucia", "lucia", &[(Note, "You unblocked Lucia"), (Mine, "Mandy is a better shot than you"), (Theirs, "put her on the phone. put her on the phone RIGHT NOW"), (Theirs, "im coming for you jason. youre cooked")], &["Your cooking is a crime", "I kept the good couch", "Prison was more fun than you", "You snore like an airboat"]);
        friend("lucia5", "Lucia", "lucia", &[(Theirs, "you put me in the hospital. the gown has DUCKS on it"), (Mine, "You still owe me 40 bucks"), (Theirs, "i took a BULLET for you. thats 40 bucks"), (Theirs, "im writing your name on my cast. then hitting it")], &["I deleted all our pictures", "Even Cal liked me more", "Bet you miss me", "You drive like you're blindfolded"]);
        friend("lucia6", "Lucia", "lucia", &[(Theirs, "im on so much medicine i almost forgave you. almost"), (Theirs, "im out. they gave me a lollipop and a REASON TO LIVE"), (Mine, "Bet you miss me"), (Theirs, "i miss my toaster. you i would run over"), (Theirs, "im coming for you jason. youre cooked")], &["You drive like you're blindfolded", "Mandy is a better shot than you", "Your cooking is a crime", "I kept the good couch"]);
        friend("lucia3", "Lucia", "lucia", &[(Mine, "I kept the good couch"), (Theirs, "that couch was stolen anyway. i stole it. its MINE"), (Mine, "Even Cal liked me more"), (Theirs, "cal thinks a lizard is his cousin jason"), (Mine, "Bet you miss me"), (Theirs, "like a mosquito misses a windshield")], &["You drive like you're blindfolded", "New phone who dis", "I never liked your music", "You still owe me 40 bucks"]);
        friend("pete2", "Pete", "pete", &[(Theirs, "couldnt sleep. want to commit a federal crime?"), (Mine, "Depends. What's the job?"), (Theirs, "same deal. 4 bales in the water, nobody around"), (Theirs, "or 6 bales of the white stuff. $152,000 but its hot. your call"), (Mine, "Give me the cocaine"), (Theirs, "its on your map. grab all 6 and get out of there")], &["On my way", "Call it off"]);
        crew("grouper-list", false, "Has work for you", "you know how to run an airboat?", 1, &[], &[]);
        crew("grouper-1", true, "Has work for you", "", 0, &[(Theirs, "you know how to run an airboat?", None), (Mine, "Depends. What's the job?", None), (Theirs, "flying in low tonight, lights off. 4 bales going down in the mangroves", None), (Theirs, "get them to skeeter before sunup. $60,000 cash", None)], &["I'm in. Send the spot", "Not tonight"]);
        crew("grouper-2", true, "On a job", "", 0, &[(Mine, "I'm in. Send the spot", None), (Theirs, "marked it. stay off the main channel", None), (Note, "4 of 4 bales picked up", None), (Theirs, "now run it to skeeter. old stilt shack out in grassrivers", None), (Theirs, "walk up slow. he dont like surprises", None)], &["On my way", "Cops are on me", "Call it off"]);
        crew("grouper-3", true, "Next run tomorrow night", "", 0, &[(Theirs, "walk up slow. he dont like surprises", None), (Note, "Sold to Skeeter for $60,000", None), (Theirs, "skeeter counted it twice. says youre alright", None), (Mine, "Got anything else?", None), (Theirs, "let the swamp cool off. tomorrow night", Some(EmBeer))], &["Text me when you fly", "How do I earn more?"]);
    }

    /// `LARP_PHONE_PAGE_OUT=<folder>`: the bed's alarm.
    #[test]
    fn alarm_page() {
        let p = |n: &str, t: &str, on| (n.to_owned(), t.to_owned(), on);
        for (name, time, half, on) in [("alarm-4pm", "4:00", "PM", false), ("alarm-midnight", "12:00", "AM", true)] {
            let page = Page {
                alarm: Some(super::Alarm {
                    title: "Alarm".into(), now: "Now 8:44 AM".into(), time: (time.into(), half.into()), length: "7 h 16 min of sleep".into(),
                    presets: vec![p("Morning", "7:00 AM", false), p("Noon", "12:00 PM", false), p("Evening", "6:00 PM", false), p("Night", "12:00 AM", on)],
                    button: "Sleep and save".into(),
                    hints: ["Left / Right: one hour".into(), "Up / Down: morning, noon, evening, night".into(), "Select: sleep     Back: get up".into()],
                }),
                ..Page::default()
            };
            let px = draw(&page, 512, 1024);
            assert_eq!(px.len(), 512 * 1024);
            // The whole screen is the page's, to its last row.
            assert_eq!([px[0], px[512 * 1024 - 1]], [[0x10, 0x14, 0x26, 255]; 2]);
            if let Some(out) = std::env::var_os("LARP_PHONE_PAGE_OUT") {
                write_png(&std::path::PathBuf::from(out).join(format!("{name}.png")), 512, 1024, &px);
            }
        }
    }

    /// `LARP_PHONE_PAGE_OUT=<folder>`: the Empire's pages.
    #[test]
    fn empire_pages() {
        use super::empire::*;
        let Some(out) = std::env::var_os("LARP_PHONE_PAGE_OUT").map(std::path::PathBuf::from) else { return };
        let pic = std::env::var_os("LARP_SHOP_PICTURES").map(std::path::PathBuf::from).unwrap_or_default();
        let s = |t: &str| t.to_owned();
        let act = |n: &str, p: &str, off| Act { name: s(n), price: s(p), off };
        let page = |at: usize, name: &str, line: &str, stand, words: [&str; 3], acts: Vec<Act>, notice: Option<&str>| Page { empire: Some(Empire {
            name: s(name), line: s(line), photo: Some(pic.join(format!("buildings/e3e000{}0.png", [0, 5, 6, 7][at]))), stand, words: words.map(s), at: (at, 4), acts, chosen: 0, hints: [s("LB RB  Next place"), s("B  Back")], notice: notice.map(s) }), ..Page::default() };
        let map = || act("Set waypoint", "", false);
        let all = || vec![act("Fill supplies", "$960", false), act("Equipment", "$45,000", false), act("Staff", "$30,000", false), act("Upgrades", "0 of 3", false), map(), act("Security", "Bought", true)];
        for (n, p) in [
            ("runs", page(0, "Sunrise RV Park Trailer", "Carrying 5 pills", Stand::Runs { stock: 11, cap: 40, supplies: 24, supply_cap: 40, worth: s("$2,750") }, ["of 40 pills", "24 of 40 supplies", "Makes 8 an hour"], all(), None)),
            ("empty", page(0, "Sunrise RV Park Trailer", "", Stand::Runs { stock: 0, cap: 40, supplies: 0, supply_cap: 40, worth: s("$0") }, ["of 40 pills", "Out of supplies", "Makes 8 an hour"], all(), Some("Not enough money. You are $960 short."))),
            ("lesson", page(0, "Sunrise RV Park Trailer", "The Kingfishers still run it", Stand::Lesson { left: 3, of: 8 }, ["more to go", "Teach them a lesson and they work for you.", ""], vec![act("Fill supplies", "$960", false), map()], None)),
            ("sale", page(1, "Westline Warehouse", "For sale", Stand::ForSale(s("$2,400,000")), ["Makes bottles of cannabis vape oil", "Up to 80, worth $160,000 at a buyer", ""], vec![act("Buy", "$2,400,000", false), map()], None)),
            ("lab-sale", page(3, "Cottonmouth Meth Lab", "For sale", Stand::ForSale(s("$80,000")), ["Makes bags of crystal", "Up to 20, worth $30,000 at a buyer", ""], vec![act("Buy", "$80,000", false), map()], None)),
            ("lab-cook", page(3, "Cottonmouth Meth Lab", "", Stand::Runs { stock: 0, cap: 20, supplies: 0, supply_cap: 20, worth: s("$0") }, ["of 20 bags of crystal", "Out of supplies", "Cooking 20, 40s left"], vec![act("Fill supplies", "$6,000", false), act("Equipment", "$24,000", false), act("Staff", "$16,000", false), act("Upgrades", "0 of 3", false), map(), act("Security", "$12,000", false)], None)),
            ("lab-done", page(3, "Cottonmouth Meth Lab", "", Stand::Runs { stock: 20, cap: 20, supplies: 20, supply_cap: 20, worth: s("$30,000") }, ["of 20 bags of crystal", "20 of 20 supplies", "Ready to pick up"], vec![act("Fill supplies", "Full", true), act("Equipment", "$24,000", false), act("Staff", "$16,000", false), act("Upgrades", "0 of 3", false), map(), act("Security", "$12,000", false)], None)),
        ] {
            write_png(&out.join(format!("empire-{n}.png")), 512, 1024, &draw(&p, 512, 1024));
        }
    }

    /// `LARP_PHONE_PAGE_OUT=<folder>`: the three main pages as the app makes them.
    #[test]
    fn classifieds_pages() {
        let Some(out) = std::env::var_os("LARP_PHONE_PAGE_OUT").map(std::path::PathBuf::from) else { return };
        let pic = std::env::var_os("LARP_SHOP_PICTURES").map(std::path::PathBuf::from).unwrap_or_default();
        let photo = |n: &str| Some(pic.join(format!("{n}.png")));
        let kinds = [("Cars", 84, "vehicles/893f984b"), ("Motorcycles & bicycles", 16, "vehicles/0e4b5625"), ("Trucks, vans & service", 31, "vehicles/f6e35ff6"), ("Boats", 14, "vehicles/090e2137"), ("Homes", 1, "buildings/3bbf01dd"), ("Garages", 21, "buildings/ea17bc53"), ("Businesses", 22, "buildings/d72e7e9f"), ("Bribes", 3, ""), ("Bodyguards", 3, "guards/42470001")];
        let mut rows: Vec<Row> = kinds.iter().map(|(n, c, p)| Row { value: Some(c.to_string()), more: true, thumb: photo(p).filter(|_| !p.is_empty()), ..Row::item(None, *n) }).collect();
        rows.push(Row { value: Some("Game's price".into()), more: true, ..Row::item(Some('$'), "Price") });
        let base = Page { back: true, money: Some("$1,025,114".into()), ..Page::default() };
        let home = Page { title: "VC Network".into(), title_mark: true, back_to: Some("Phone".into()), kicker: Some("Buy anything in Leonida".into()), footer: Some("A  Open     LB RB  Skip     B  Close".into()), chosen: Some(0), rows, ..base.clone() };
        let car = |n: &str, p: &str, v: &str| Row { value: Some(v.into()), thumb: photo(p), ..Row::item(None, n) };
        let list = Page {
            title: "Cars".into(), back_to: Some("VC Network".into()), kicker: Some("2 of 84".into()), footer: Some("A  Look     LB RB  Skip 8     B  Back".into()), chosen: Some(2),
            rows: vec![
                Row { fill: 1.0, ..Row::of(RowKind::Chips, None, "A to Z\nCheapest\nCan afford") },
                car("Outlaw", "vehicles/0e4b5625", "$24,500"), car("Dominator", "vehicles/893f984b", "$38,000"), car("'90 Elegy", "vehicles/f856efdb", "$52,000"),
                Row { value: None, tag: Some("Yours x2".into()), ..car("'74 Vamos", "vehicles/ff4fb00a", "") },
                car("Fire Truck", "vehicles/f6e35ff6", "$550,000"), car("Benefactor Schwartzer Special Edition", "vehicles/f856efdb", "$1,250,000"),
            ],
            ..base.clone()
        };
        let item = Page {
            title: "Dominator".into(), back_to: Some("Cars".into()), kicker: Some("Listing 23 of 84 \u{b7} Cars".into()), footer: Some("A  Choose     B  Back".into()), chosen: Some(2), picture: photo("vehicles/893f984b"),
            rows: vec![
                Row { detail: Some("Popular muscle car with an imposing profile. Parked in a free spot of a garage you own, and in My Vehicles at once.".into()), ..Row::of(RowKind::Note, None, "") },
                Row { value: Some("$987,114".into()), ..Row::of(RowKind::State, None, "Bank after") },
                Row { value: Some("$38,000".into()), ..Row::of(RowKind::Button, None, "Buy") },
            ],
            ..base.clone()
        };
        let parked = |n: &str, p: &str, v: Option<&str>, d: &str| Row { value: v.map(Into::into), detail: Some(d.into()), disabled: v.is_none(), thumb: photo(p), ..Row::item(None, n) };
        let sell = Page {
            title: "Sell a vehicle".into(), back_to: Some("VC Network".into()), kicker: Some("1 of 4".into()), footer: Some("A  Look     B  Back".into()), chosen: Some(0),
            rows: vec![parked("Dominator", "vehicles/893f984b", Some("$10,000"), "7th Avenue Garage"), parked("Growler", "vehicles/f856efdb", None, "Empty the trunk first."), parked("'74 Vamos", "vehicles/ff4fb00a", Some("$18,000"), "Port Gellhorn Station Garage"), parked("Outlaw", "vehicles/0e4b5625", None, "It is out. Park it first.")],
            ..base.clone()
        };
        let one = Page {
            title: "Dominator".into(), back_to: Some("Your vehicles".into()), footer: Some("A  Choose     B  Back".into()), chosen: Some(4), picture: photo("vehicles/893f984b"),
            rows: vec![
                Row { detail: Some("VC Network buys it back for half its price. It leaves your garage for good, with everything fitted to it.".into()), ..Row::of(RowKind::Note, None, "") },
                Row { value: Some("7th Avenue Garage".into()), ..Row::of(RowKind::State, None, "Parked at") },
                Row { value: Some("1".into()), ..Row::of(RowKind::State, None, "Spot") },
                Row::of(RowKind::Button, None, "Keep it"),
                Row { value: Some("$10,000".into()), ..Row::of(RowKind::Button, None, "Sell it") },
            ],
            ..base.clone()
        };
        for (n, p) in [("6sell", &sell), ("7one", &one)] {
            write_png(&out.join(format!("new-{n}.png")), 512, 1024, &draw(p, 512, 1024));
        }
        let shop = Page {
            title: "Peewees - Belville".into(), back_to: Some("Businesses".into()), kicker: Some("Listing 14 of 22 \u{b7} Businesses".into()), footer: Some("A  Choose     B  Back".into()), chosen: Some(4), picture: photo("buildings/d72e7e9f"),
            rows: vec![
                Row { detail: Some("A diner partnership. Its takings go straight into your bank.".into()), ..Row::of(RowKind::Note, None, "") },
                Row { value: Some("$8,400".into()), ..Row::of(RowKind::State, None, "Ready to collect") },
                Row { value: Some("12/40".into()), fill: 0.3, ..Row::of(RowKind::Bar, None, "Supplies") },
                Row::of(RowKind::Button, None, "Show on the map"),
                Row { value: Some("$8,400".into()), detail: Some("Keeps the takings safe while you are away.".into()), ..Row::of(RowKind::Button, None, "Night safe") },
                Row { value: Some("1 of 2".into()), ..Row::of(RowKind::Button, None, "Upgrades") },
            ],
            notice: Some("Not enough money. You are $25,865,316 short.".into()), notice_refused: true,
            ..base
        };
        for (n, p) in [("1home", &home), ("2list", &list), ("3item", &item), ("4shop", &shop)] {
            write_png(&out.join(format!("new-{n}.png")), 512, 1024, &draw(p, 512, 1024));
        }
        write_png(&out.join("new-5end.png"), 512, 1024, &draw(&Page { chosen: Some(10), ..home }, 512, 1024));
    }

    /// `LARP_PHONE_PAGE_OUT=<folder>`: sample pages drawn to PNG files.
    #[test]
    fn sample_pages() {
        let Some(out) = std::env::var_os("LARP_PHONE_PAGE_OUT") else { return };
        let out = std::path::PathBuf::from(out);
        let pictures = std::env::var_os("LARP_SHOP_PICTURES").map(std::path::PathBuf::from).unwrap_or_default();
        let groups = [("Cars", '\u{1F697}', 98), ("Motorcycles & bicycles", '\u{1F3CD}', 16), ("Boats", '\u{1F6A4}', 5), ("Garages", '\u{1F17F}', 21), ("Homes", '\u{1F3E0}', 9)];
        let mut rows: Vec<Row> = groups.iter().map(|(n, i, c)| Row { detail: Some(format!("{c} for sale")), more: true, ..Row::item(Some(*i), *n) }).collect();
        rows.push(Row { detail: Some("A changes it".into()), value: Some("Game's price".into()), ..Row::item(Some('\u{1F4B0}'), "Price") });
        let home = Page { title: "VC Network".into(), title_mark: true, back: true, chosen: Some(1), money: Some("$1,234,567".into()), rows, ..Page::default() };
        let cars = ["Banshee", "Buffalo", "Carbonizzare", "Cheetah Classic", "Comet S2", "Coquette", "Dominator", "Elegy", "Emerus", "Sultan", "Tempesta"];
        let list = Page {
            title: "Cars".into(),
            back: true,
            chosen: Some(9),
            rows: cars.iter().enumerate().map(|(i, c)| Row { value: Some(format!("${},{:03}", 5 + i * 3, (i * 250) % 1000)), tag: (i == 3).then(|| "Owned".to_owned()), thumb: Some(pictures.join("vehicles").join(["207709b7.png", "66a60ae5.png", "10b20896.png"][i % 3])), ..Row::item(None, *c) }).collect(),
            money: Some("$1,234,567".into()),
            footer: Some("10 / 98".into()),
            ..Page::default()
        };
        let item = Page {
            title: "Sultan".into(),
            back: true,
            chosen: Some(1),
            rows: vec![
                Row { detail: Some("Car. Parked in a free spot of a garage you own; it is in My Vehicles at once and can be requested.".into()), value: Some("$5,400".into()), ..Row::of(RowKind::Note, None, "Cars") },
                Row { tag: None, ..Row::of(RowKind::Button, Some('\u{2714}'), "Buy for $5,400") },
                Row { value: Some("12/40".into()), fill: 0.3, ..Row::of(RowKind::Bar, None, "Supplies") },
                Row { disabled: true, ..Row::of(RowKind::Button, Some('\u{2714}'), "Staff: bought") },
            ],
            picture: Some(pictures.join("vehicles").join("207709b7.png")),
            no_picture: Some("No photo yet".into()),
            ..Page::default()
        };
        let home2 = Page {
            title: "Port Gellhorn Motel Suite".into(),
            back: true,
            chosen: Some(1),
            rows: vec![
                Row { detail: Some("A home of your own: its blip shows on the map; hold Y at its door to go in. This home is yours. Garage spots: 1, vehicles parked: 0.".into()), value: Some("Owned".into()), ..Row::of(RowKind::Note, None, "Homes") },
                Row { disabled: true, ..Row::of(RowKind::Button, Some('\u{2022}'), "Owned") },
            ],
            picture: Some(pictures.join("buildings").join("85e736e9.png")),
            picture2: Some(pictures.join("buildings").join("85e736e9-inside.png")),
            money: Some("$1,234,567".into()),
            ..Page::default()
        };
        let px = draw(&home2, 512, 1024);
        write_png(&out.join("page-home2.png"), 512, 1024, &px);
        // A home's Customize page (shoppacks.rs): packs with their text.
        let packs = Page {
            title: "Customize: Vice Seven Condo".into(),
            back: true,
            chosen: Some(1),
            rows: vec![
                Row { detail: Some("Add to Vice Seven Condo. What you buy is in place at once if you are inside, and stays with the home.".into()), value: Some("2 of 4 installed".into()), ..Row::of(RowKind::Note, None, "Homes") },
                Row { value: Some("$2,500".into()), detail: Some("A shower. Hold Y in it to get clean: 20 minutes pass.".into()), ..Row::of(RowKind::Button, None, "Buy shower") },
                Row { value: Some("$6,000".into()), detail: Some("A treadmill. Press Y at it to run. It takes the kettlebell's corner: buying it takes the kettlebell out.".into()), ..Row::of(RowKind::Button, None, "Buy treadmill") },
                Row { value: Some("Installed".into()), ..Row::of(RowKind::State, None, "Kettlebell") },
                Row { value: Some("Installed".into()), ..Row::of(RowKind::State, None, "25 lb kettlebell") },
            ],
            picture: Some(pictures.join("buildings").join("5c9c70e7.png")),
            money: Some("$1,234,567".into()),
            ..Page::default()
        };
        let px = draw(&packs, 512, 1024);
        write_png(&out.join("page-packs.png"), 512, 1024, &px);
        let bought = Page { notice: Some("Sultan: bought for $5,400 and parked. It is in the phone's My Vehicles list, under Garage.".into()), ..item.clone() };
        let banner = Page {
            rows: vec![Row { detail: Some("Press Y: vehicles and property".into()), value: Some("Y".into()), ..Row::of(RowKind::Button, Some('\u{1F6CD}'), "Shop") }],
            chosen: Some(0),
            banner: true,
            ..Page::default()
        };
        for (name, page) in [("home", &home), ("list", &list), ("item", &item), ("bought", &bought), ("banner", &banner)] {
            let px = draw(page, 512, 1024);
            write_png(&out.join(format!("page-{name}.png")), 512, 1024, &px);
        }
        // The home-screen icon over the title's home screen (run 220's dump,
        // half size: doubled), only the region copied.
        if let Some(home) = std::env::var_os("LARP_PHONE_HOME_DUMP").and_then(|p| std::fs::read(p).ok()).and_then(|b| super::super::png::decode(&b).ok()) {
            let page = Page { home_icon: true, ..Page::default() };
            let px = draw(&page, 512, 1024);
            let mut out_px: Vec<[u8; 4]> = (0..1024u32 * 512).map(|i| {
                let (x, y) = (i % 512, i / 512);
                let p = home.pixels[((y / 2).min(home.height - 1) * home.width + (x / 2).min(home.width - 1)) as usize];
                [p[0], p[1], p[2], 255]
            }).collect();
            for [x0, y0, x1, y1] in region(&page, 512, 1024) {
                for y in y0..y1 {
                    for x in x0..x1 {
                        out_px[(y * 512 + x) as usize] = px[(y * 512 + x) as usize];
                    }
                }
            }
            write_png(&out.join("page-home-icon.png"), 512, 1024, &out_px);
            // Chosen with the d-pad, the title's ring (on slot
            // LARP_PHONE_RING_SLOT, else 0) taken away.
            let ring: u8 = std::env::var("LARP_PHONE_RING_SLOT").ok().and_then(|v| v.parse().ok()).unwrap_or(0);
            let base: Vec<[u8; 4]> = if home.width == 512 {
                home.pixels.iter().map(|p| [p[0], p[1], p[2], 255]).collect()
            } else {
                (0..1024u32 * 512).map(|i| {
                    let (x, y) = (i % 512, i / 512);
                    let p = home.pixels[((y / 2).min(home.height - 1) * home.width + (x / 2).min(home.width - 1)) as usize];
                    [p[0], p[1], p[2], 255]
                }).collect()
            };
            let page = Page { home_icon: true, home_selected: true, ring_off: Some(ring), no_badge: true, ..Page::default() };
            let px = draw_on(&page, 512, 1024, Some(&base));
            let mut out_px = base.clone();
            for [x0, y0, x1, y1] in region(&page, 512, 1024) {
                for y in y0..y1 {
                    for x in x0..x1 {
                        out_px[(y * 512 + x) as usize] = px[(y * 512 + x) as usize];
                    }
                }
            }
            write_png(&out.join("page-home-chosen.png"), 512, 1024, &out_px);
        }
    }
}

/// The picture at `path` read and scaled to cover `w` x `h` (centred),
/// kept for the next drawing (lists draw the same thumbnails again).
fn scaled(path: &std::path::Path, w: u32, h: u32) -> Option<std::sync::Arc<super::png::Image>> {
    scaled_photo(path.to_owned(), w, h)
}

/// `img` made to fill a square of `side`: smaller by the mean of what a pixel
/// covers, larger smoothly.
fn smooth(img: &super::png::Image, side: u32) -> super::png::Image {
    let (w, h) = (img.width as f32, img.height as f32);
    let step = (w / side as f32, h / side as f32);
    // (So many looks across a pixel that none of the picture is passed over.)
    let n = (step.0.max(step.1).ceil() as u32).max(1);
    let at = |x: f32, y: f32, k: usize| {
        let (x, y) = ((x - 0.5).clamp(0.0, w - 1.0), (y - 0.5).clamp(0.0, h - 1.0));
        let (x0, y0) = (x as u32, y as u32);
        let (x1, y1) = ((x0 + 1).min(img.width - 1), (y0 + 1).min(img.height - 1));
        let p = |x: u32, y: u32| f32::from(img.pixels[(y * img.width + x) as usize][k]);
        let (fx, fy) = (x - x0 as f32, y - y0 as f32);
        (p(x0, y0) * (1.0 - fx) + p(x1, y0) * fx) * (1.0 - fy) + (p(x0, y1) * (1.0 - fx) + p(x1, y1) * fx) * fy
    };
    let part = |i: u32, j: u32| i as f32 + (j as f32 + 0.5) / n as f32;
    let pixels = (0..side * side).map(|i| std::array::from_fn(|k| {
        let sum: f32 = (0..n * n).map(|j| at(part(i % side, j % n) * step.0, part(i / side, j / n) * step.1, k)).sum();
        (sum / (n * n) as f32).round() as u8
    })).collect();
    super::png::Image { width: side, height: side, pixels }
}

type PhotoKey = (PathBuf, u32, u32);
type Photo = std::sync::Arc<super::png::Image>;

#[derive(Default)]
struct PhotoCache {
    entries: std::collections::HashMap<PhotoKey, (u64, Option<Photo>)>,
    tick: u64,
}

impl PhotoCache {
    const LIMIT: usize = 400;

    // Retain cached misses too. Opening one more product should never
    // evict the rest of the visible page and decode it all over again.
    fn get(&mut self, key: &PhotoKey) -> Option<Option<Photo>> {
        let (seen, photo) = self.entries.get_mut(key)?;
        self.tick += 1;
        *seen = self.tick;
        Some(photo.clone())
    }

    fn put(&mut self, key: PhotoKey, photo: Option<Photo>) {
        self.tick += 1;
        self.entries.insert(key, (self.tick, photo));
        if self.entries.len() > Self::LIMIT {
            // Scan only on a new size or product once the cache is full.
            if let Some(oldest) = self.entries.iter().min_by_key(|(_, entry)| entry.0).map(|(k, _)| k.clone()) {
                self.entries.remove(&oldest);
            }
        }
    }
}

/// `img` made to cover `w` x `h`.
fn cover(img: &super::png::Image, w: u32, h: u32) -> super::png::Image {
    // Cover: the larger scale, centred; each target pixel the average
    // of the source pixels it covers (area), so thumbnails stay sharp
    // without shimmer.
    let s = (w as f32 / img.width as f32).max(h as f32 / img.height as f32);
    let (ox, oy) = ((img.width as f32 * s - w as f32) / 2.0, (img.height as f32 * s - h as f32) / 2.0);
    let mut pixels = Vec::with_capacity((w * h) as usize);
    for y in 0..h {
        for x in 0..w {
            let sx0 = ((x as f32 + ox) / s).floor().max(0.0) as u32;
            let sy0 = ((y as f32 + oy) / s).floor().max(0.0) as u32;
            let sx1 = (((x + 1) as f32 + ox) / s).ceil().min(img.width as f32) as u32;
            let sy1 = (((y + 1) as f32 + oy) / s).ceil().min(img.height as f32) as u32;
            let (mut acc, mut n) = ([0u32; 3], 0u32);
            for sy in sy0.min(img.height - 1)..sy1.max(sy0 + 1).min(img.height) {
                for sx in sx0.min(img.width - 1)..sx1.max(sx0 + 1).min(img.width) {
                    let p = img.pixels[(sy * img.width + sx) as usize];
                    for k in 0..3 {
                        acc[k] += u32::from(p[k]);
                    }
                    n += 1;
                }
            }
            let n = n.max(1);
            pixels.push([(acc[0] / n) as u8, (acc[1] / n) as u8, (acc[2] / n) as u8]);
        }
    }
    super::png::Image { width: w, height: h, pixels }
}

fn scaled_photo(path: PathBuf, w: u32, h: u32) -> Option<Photo> {
    static CACHE: std::sync::LazyLock<std::sync::Mutex<PhotoCache>> = std::sync::LazyLock::new(Default::default);
    let key = (path, w, h);
    if let Some(hit) = CACHE.lock().unwrap_or_else(|e| e.into_inner()).get(&key) {
        return hit;
    }
    let image = std::fs::read(&key.0).ok().and_then(|bytes| super::png::decode(&bytes).ok());
    let made = image.map(|img| std::sync::Arc::new(cover(&img, w, h)));
    CACHE.lock().unwrap_or_else(|e| e.into_inner()).put(key, made.clone());
    made
}

#[cfg(all(test, target_os = "linux"))]
mod desk_tests {
    use super::*;

    fn desk(open: Option<usize>) -> Desk {
        use AppIcon::*;
        let apps = [(Shillow, "Shillow"), (Market, "Market"), (Garage, "Garage"), (Homes, "Homes & Storage"), (Business, "ZitBuySell"), (Underworld, "Underworld"), (Messages, "Messages"), (Weather, "Weather & Time"), (Bank, "Bank"), (Help, "Help"), (Casino, "Casino")];
        Desk {
            who: "Jason".into(), apps: apps.map(|a| (a.0, a.1.to_owned())).to_vec(), chosen: open.unwrap_or(0), open, badges: vec![(6, 2)],
            bank: "$1,204,500".into(), time: "10:40 AM".into(), day: "Tuesday".into(),
            wall: std::env::var_os("DESK_WALL").map(Into::into), credit: "A NAME|of somebody".into(), ..Desk::default()
        }
    }

    /// The casino's picture on the computer: put into the kept screen it is
    /// the same as all of it drawn again, and far faster.
    #[test]
    fn a_moving_picture_is_put_into_the_kept_screen() {
        let raw = |k: usize| Some(std::sync::Arc::new((0..512 * 1024).map(|i| [(i * k) as u8, (i / 512) as u8, (i % 512 / 2) as u8, 255]).collect::<Vec<[u8; 4]>>()));
        let page = |k, bank: &str| Page { raw: raw(k), desk: Some(Desk { bank: bank.into(), ..desk(Some(1)) }), ..Page::default() };
        let mut m = super::Moving::default();
        for (k, bank) in [(1, "$5"), (3, "$5"), (7, "$9")] {
            let p = page(k, bank);
            let begun = std::time::Instant::now();
            let px = m.draw(&p, WIDE.0, WIDE.1);
            println!("moving {k}: {} ms", begun.elapsed().as_millis());
            assert!(px == draw(&p, WIDE.0, WIDE.1), "{k}");
        }
    }

    /// With DESK_OUT=<folder> each page is written there as a PNG.
    #[test]
    fn every_kind_of_page_is_drawn_on_the_computer() {
        let pic = |n: &str| std::env::var_os("DESK_PICS").map(|d| PathBuf::from(d).join(n)).filter(|p| p.exists());
        let item = |n: &str, d: Option<&str>, v: &str, p: Option<PathBuf>| Row { detail: d.map(Into::into), value: Some(v.into()), thumb: p, ..Row::item(None, n) };
        let list = |rows: Vec<Row>, at| Page { title: "Homes".into(), back_to: Some("Homes & Storage".into()), kicker: Some("2 of 9".into()), money: Some("$1,204,500".into()), footer: Some("A  Look     LB RB  Skip 8     B  Back".into()), rows, chosen: Some(at), ..Page::default() };
        let homes = pic("home.png");
        let mut rows = vec![Row { fill: 1.0, ..Row::of(RowKind::Chips, None, "By price\nBy name\nWhat I can afford") }];
        rows.extend(["Star Point", "Belville pool house", "Bayside", "Private island", "Waning Sands", "Salton", "Kelly County", "Northwest trailer"].iter().map(|n| item(n, (*n == "Waning Sands").then_some("Yours"), "$165,000", homes.clone())));
        let one = Page {
            picture: homes.clone(), picture2: homes.clone(), title: "Star Point".into(), back_to: Some("Homes".into()), kicker: Some("Listing 1 of 9".into()), money: Some("$1,204,500".into()),
            footer: Some("A  Choose     B  Back".into()), chosen: Some(4), notice: Some("Star Point: buy for $1,650,000...".into()),
            rows: vec![
                Row { detail: Some("A white house by the water with a roof deck, a dock and room for four cars. Quiet neighbours, loud parties.".into()), ..Row::of(RowKind::Note, None, "") },
                Row { value: Some("Unavailable for comment".into()), ..Row::of(RowKind::State, None, "Previous owner") },
                Row { value: Some("$445,500".into()), ..Row::of(RowKind::State, None, "You still need") },
                Row { value: Some("3 of 4".into()), fill: 0.75, ..Row::of(RowKind::Bar, None, "Garage") },
                Row { value: Some("$1,650,000".into()), ..Row::of(RowKind::Button, None, "Buy") },
                Row { value: Some("$4,000 a day".into()), detail: Some("The first day is paid now.".into()), ..Row::of(RowKind::Button, None, "Rent") },
            ],
            ..Page::default()
        };
        let sh = |view, tab, chosen| Page { shillow: Some(Shillow { cash: "$1,204,500".into(), tab, view, chosen, hints: ["A  Look".into(), "LB RB  Tabs".into(), "B  Back".into()], notice: None }), ..Page::default() };
        let listing = |n: &str| Listing { name: n.into(), line: "White house by the water".into(), price: "$1,650,000".into(), change: "+2.1% this week".into(), tone: Tone::Good, photo: homes.clone(), sketch: Sketch::House };
        let hold = |n: &str| Holding { name: n.into(), state: "Rented, $900 a day".into(), paid: "$165k".into(), worth: "$181k".into(), gain: "+9%".into(), tone: Tone::Good };
        let hub = Page { network: Some(Network::default()), ..Page::default() };
        let pages = [
            ("login", Desk { login: true, ..desk(None) }, hub.clone()),
            ("desktop", desk(None), hub),
            ("list", desk(Some(3)), list(rows, 5)),
            ("thing", desk(Some(3)), one),
            ("homes", desk(Some(0)), sh(ShillowView::Listings(vec![listing("Star Point"), listing("Belville pool house"), Listing { photo: None, sketch: Sketch::Trailer, ..listing("South Keys trailer") }, listing("Bayside")]), Some(1), 1)),
            ("property", desk(Some(0)), sh(ShillowView::Property { photo: homes.clone(), sketch: Sketch::House, name: "Star Point".into(), value: "$1,650,000".into(), worth: vec![1.0, 1.4, 1.2, 1.9, 2.4], tone: Tone::Good, facts: vec![("Paid".into(), "$1,500,000".into(), Tone::Plain), ("Gain".into(), "+$150,000".into(), Tone::Good), ("Rent".into(), "$4,000 a day".into(), Tone::Plain)], buttons: vec!["Rent it out".into(), "Sell for $1,650,000".into(), "Show on map".into()] }, None, 1)),
            ("statement", desk(Some(0)), sh(ShillowView::Statement { worth: "$1,981,000".into(), paid: "Paid $1,815,000".into(), gain: "+$166,000".into(), tone: Tone::Good, parts: [(0.5, "Rented 50%".into()), (0.3, "Empty 30%".into()), (0.2, "Land 20%".into())], rows: ["Star Point", "Waning Sands", "Salton"].map(hold).to_vec(), total: ["$1.8m".into(), "$1.98m".into(), "+9%".into()], rent: "$4,900 a day".into() }, Some(0), 1)),
            ("bank", desk(Some(8)), Page { bank: Some(Bank::default()), ..Page::default() }),
        ];
        for (name, desk, page) in pages {
            let begun = std::time::Instant::now();
            let px = draw(&Page { desk: Some(desk), ..page }, WIDE.0, WIDE.1);
            println!("{name}: {} ms", begun.elapsed().as_millis());
            assert_eq!(px.len(), 1920 * 1080, "{name}");
            // The bar of keys is always at its foot.
            assert_eq!(px[1079 * 1920 + 4], [0x17, 0x22, 0x2d, 255], "{name}");
            if let Some(dir) = std::env::var_os("DESK_OUT") {
                std::fs::write(PathBuf::from(dir).join(format!("{name}.png")), super::super::png::encode(WIDE.0, WIDE.1, &px, true)).unwrap();
            }
        }
    }
}
