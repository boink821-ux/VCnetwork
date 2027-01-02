//! VC Network on a computer (the owner's pick of three looks, 2026-12-30: an
//! everyday desktop, their own wallpaper with its credit line). The pages are
//! the phone app's; here they are drawn 1920 x 1080. Lists, one thing's page
//! and Shillow have a wide look of their own; every other view is the phone's
//! picture in a window. Units are pixels of a screen 1920 wide.
use super::{AppIcon, Canvas, Page, Row, RowKind, SANS, network, shillow};
use larp_i18n::tr;
use std::path::PathBuf;

#[path = "desk_bank.rs"]
mod wbank;
#[path = "desk_help.rs"]
mod whelp;
#[path = "desk_tunes.rs"]
mod wtunes;
#[path = "desk_chat.rs"]
mod wchat;
#[path = "desk_weather.rs"]
mod wweather;
#[path = "desk_alley.rs"]
mod walley;
#[path = "desk_hits.rs"]
mod whits;
#[path = "desk_empire.rs"]
mod wempire;
#[path = "desk_term.rs"]
pub mod term;

pub const WIDE: (u32, u32) = (1920, 1080);

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Desk {
    /// Not logged in yet: only whose computer it is.
    pub login: bool,
    pub who: String,
    pub apps: Vec<(AppIcon, String)>,
    pub chosen: usize,
    /// The app whose window is open.
    pub open: Option<usize>,
    pub badges: Vec<(usize, u32)>,
    pub bank: String,
    pub time: String,
    pub day: String,
    pub wall: Option<PathBuf>,
    /// The wallpaper's credit: a name in red, a bar, the rest.
    pub credit: String,
}

/// Icons under each other on the desktop.
pub const DOWN: usize = 7;

pub(super) const BLUE: u32 = 0x1767b3;
pub(super) const INK: u32 = 0x1c2630;
pub(super) const GREY: u32 = 0x56626e;
pub(super) const RULE: u32 = 0xd7dee5;
pub(super) const PALE: u32 = 0xf1f4f7;
pub(super) const WHITE: u32 = 0xffffff;
pub(super) const ORANGE: u32 = 0xff7a00;
pub(super) const GOOD: u32 = 0x1b7a3a;
pub(super) const BAD: u32 = 0xb4281e;
const BAR_Y: f32 = 972.0;
const HINT_Y: f32 = 1036.0;
/// The window's title bar.
const CAP: f32 = 50.0;
/// The phone's picture in a window.
const PANE: (u32, u32) = (444, 888);
const PANE_AT: [f32; 2] = [900.0, 14.0];

/// A box: left, top, width, height.
pub(super) type Area = [f32; 4];

fn own(icon: AppIcon) -> Option<&'static [u8]> {
    use std::sync::OnceLock;
    static ALL: [OnceLock<Option<Vec<u8>>>; 14] = [const { OnceLock::new() }; 14];
    let (at, bytes): (usize, &[u8]) = match icon {
        AppIcon::Shillow => (0, include_bytes!("desktop/shillow.png")),
        AppIcon::Market => (1, include_bytes!("desktop/market.png")),
        AppIcon::Garage => (2, include_bytes!("desktop/garage.png")),
        AppIcon::Homes => (3, include_bytes!("desktop/homes.png")),
        AppIcon::Business => (4, include_bytes!("desktop/zit.png")),
        AppIcon::Underworld => (5, include_bytes!("desktop/under.png")),
        AppIcon::Messages => (6, include_bytes!("desktop/msg.png")),
        AppIcon::Weather => (7, include_bytes!("desktop/weather.png")),
        AppIcon::Bank => (8, include_bytes!("desktop/bank.png")),
        AppIcon::Help => (9, include_bytes!("desktop/help.png")),
        AppIcon::Casino => (10, include_bytes!("desktop/casino.png")),
        AppIcon::Settings => (12, include_bytes!("desktop/settings.png")),
        AppIcon::Terminal => (13, include_bytes!("desktop/terminal.png")),
        AppIcon::Mine => (11, include_bytes!("desktop/start.png")),
        other => return network::picture(other),
    };
    ALL[at].get_or_init(|| super::super::png::icon_rgba(bytes).map(|p| p.2)).as_deref()
}

impl Canvas {
    /// `rgb` over a rounded box, seen through by `cover`.
    pub(super) fn veil(&mut self, [x, y, w, h]: Area, r: f32, rgb: u32, cover: f32) {
        let at = [self.px(x), self.px(y), self.px(x + w), self.px(y + h)];
        self.laid(at, r * self.u, rgb, cover);
    }

    /// A box with an edge `t` wide.
    pub(super) fn framed(&mut self, [x, y, w, h]: Area, r: f32, t: f32, edge: u32, fill: u32) {
        self.block(x, y, w, h, r, edge);
        self.block(x + t, y + t, w - 2.0 * t, h - 2.0 * t, (r - t).max(0.0), fill);
    }

    pub(super) fn app_icon(&mut self, icon: AppIcon, x: f32, y: f32, side: f32) {
        if let Some(p) = own(icon) {
            self.icon(p, x, y, side);
        }
    }

    /// The photo at `path` over the box; an app's icon on a plain one if
    /// there is none.
    pub(super) fn shot(&mut self, path: Option<&PathBuf>, [x, y, w, h]: Area, r: f32, or: AppIcon) {
        let at = (self.px(x), self.px(y), self.px(x + w), self.px(y + h));
        if !path.is_some_and(|p| self.picture(p, at.0, at.1, at.2, at.3, r * self.u)) {
            self.block(x, y, w, h, r, 0xdfe8f0);
            let side = (h * 0.5).min(150.0);
            self.app_icon(or, x + (w - side) / 2.0, y + (h - side) / 2.0, side);
        }
    }

    /// One line with its middle at `y`.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn line(&mut self, x: f32, y: f32, w: f32, size: f32, weight: i32, rgb: u32, text: &str, align: u8) {
        self.print(x, y - size * 0.67, w, size, weight, rgb, text, align);
    }

    /// Lines of a text from `y` down, `most` at most; where it ends.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn para(&mut self, x: f32, y: f32, w: f32, size: f32, rgb: u32, text: &str, most: usize) -> f32 {
        let lines = self.wrap_px(text, self.px(w), SANS, size);
        let step = size * 1.36;
        for (i, l) in lines.iter().take(most).enumerate() {
            self.print(x, y + i as f32 * step, w + 6.0, size, 400, rgb, l, 0);
        }
        y + lines.len().min(most) as f32 * step
    }

    pub(super) fn lines_of(&self, text: &str, w: f32, size: f32) -> usize {
        self.wrap_px(text, self.px(w), SANS, size).len()
    }

    /// A button; the chosen one is full, with the orange ring round it.
    pub(super) fn push(&mut self, at: Area, text: &str, value: Option<&str>, on: bool, colour: u32) {
        let [x, y, w, h] = at;
        if on {
            self.block(x - 7.0, y - 7.0, w + 14.0, h + 14.0, 14.0, ORANGE);
            self.block(x - 3.0, y - 3.0, w + 6.0, h + 6.0, 11.0, WHITE);
        }
        self.framed(at, 8.0, 2.0, if on { colour } else { 0x9fb0bf }, if on { colour } else { WHITE });
        let ink = if on { WHITE } else { INK };
        match value {
            Some(v) => {
                self.line(x + w - 22.0, y + h / 2.0, w * 0.45, 25.0, 700, ink, v, 2);
                self.line(x + 22.0, y + h / 2.0, w * 0.55 - 30.0, 24.0, 700, ink, text, 0);
            }
            None => self.line(x + w / 2.0, y + h / 2.0, w - 30.0, 24.0, 700, ink, text, 1),
        }
    }
}

/// The wallpaper at this size, BGRA (read and scaled once).
fn wall(path: &PathBuf, w: u32, h: u32) -> Option<std::sync::Arc<Vec<u8>>> {
    type Kept = Option<(PathBuf, u32, std::sync::Arc<Vec<u8>>)>;
    static KEPT: std::sync::Mutex<Kept> = std::sync::Mutex::new(None);
    let mut kept = KEPT.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((p, wide, px)) = kept.as_ref()
        && p == path && *wide == w
    {
        return Some(px.clone());
    }
    let img = super::super::png::decode(&std::fs::read(path).ok()?).ok()?;
    let img = super::cover(&img, w, h);
    let px = std::sync::Arc::new(img.pixels.iter().flat_map(|p| [p[2], p[1], p[0], 255]).collect::<Vec<u8>>());
    *kept = Some((path.clone(), w, px.clone()));
    Some(px)
}

/// The page on the computer's screen: RGBA rows.
pub fn draw(page: &Page, desk: &Desk, width: u32, height: u32) -> Vec<[u8; 4]> {
    let mut canvas = Canvas::new(width, height);
    let c = &mut canvas;
    c.u = width as f32 / WIDE.0 as f32;
    // (A program of the whole screen: nothing of the desktop is seen.)
    if let Some(t) = page.term.as_ref().filter(|_| !desk.login) {
        term::paint(c, t, desk);
        return canvas.pixels();
    }
    let papered = desk.wall.as_ref().and_then(|p| wall(p, width, height)).is_some_and(|px| {
        let to = c.surface.bytes();
        to.len() == px.len() && { to.copy_from_slice(&px); true }
    });
    if !papered {
        for y in 0..c.h {
            let rgb = super::mix(0x1d3f63, 0xd9774f, y as f32 / c.h as f32);
            for x in 0..c.w {
                c.blend(x, y, rgb, 1.0);
            }
        }
    }
    let mut hints = foot(page);
    if desk.login {
        login(c, desk);
        hints = vec![tr("A  Log in"), tr("B  Stand up")];
    } else {
        icons(c, desk);
    }
    if papered && !desk.credit.is_empty() {
        credit(c, &desk.credit);
    }
    if !desk.login {
        bar(c, desk);
        if let Some((icon, name)) = desk.open.and_then(|i| desk.apps.get(i)) {
            window(c, page, *icon, name);
        } else {
            hints = vec![tr("A  Open"), tr("B  Log off")];
            if let Some(line) = page.network.as_ref().and_then(|n| n.notice.as_ref()) {
                toast(c, line, false, 960.0, 60.0);
            }
        }
    }
    keys(c, &hints);
    canvas.pixels()
}

fn credit(c: &mut Canvas, line: &str) {
    let (name, rest) = line.split_once('|').unwrap_or(("", line));
    let (bold, plain) = (c.font(19.0, 700, SANS), c.font(19.0, 600, SANS));
    let a = c.measure(&bold, name) as f32 / c.u;
    let b = c.measure(&plain, rest) as f32 / c.u;
    let w = a + b + 40.0;
    let x = 1900.0 - w;
    c.veil([x, 926.0, w, 38.0], 6.0, 0, 0.72);
    c.line(x + 14.0, 945.0, a + 8.0, 19.0, 700, 0xff4a52, name, 0);
    c.line(x + a + 24.0, 945.0, b + 8.0, 19.0, 600, WHITE, rest, 0);
}

fn login(c: &mut Canvas, desk: &Desk) {
    for x in 0..c.w {
        let t = 0.68 - 0.62 * (x as f32 / c.w as f32 / 0.65).min(1.0);
        for y in 0..c.h {
            c.blend(x, y, 0, t);
        }
    }
    let mid = 460.0;
    c.circle(mid * c.u, 180.0 * c.u, 85.0 * c.u, WHITE);
    c.circle(mid * c.u, 180.0 * c.u, 81.0 * c.u, BLUE);
    c.line(mid, 178.0, 120.0, 88.0, 700, WHITE, &desk.who.chars().take(1).collect::<String>(), 1);
    c.line(mid, 318.0, 480.0, 50.0, 700, WHITE, &desk.who, 1);
    c.block(210.0, 372.0, 500.0, 66.0, 8.0, 0xf4f6f8);
    for i in 0..8 {
        c.circle((mid + (i as f32 - 3.5) * 26.0) * c.u, 405.0 * c.u, 7.0 * c.u, INK);
    }
    // (Over the dark: no white under the ring.)
    c.block(203.0, 455.0, 514.0, 80.0, 14.0, ORANGE);
    c.block(210.0, 462.0, 500.0, 66.0, 8.0, BLUE);
    c.line(mid, 495.0, 400.0, 26.0, 700, WHITE, &tr("Log in"), 1);
}

fn icons(c: &mut Canvas, desk: &Desk) {
    let across = desk.apps.len().div_ceil(DOWN).max(1) as f32;
    c.veil([0.0, 0.0, 20.0 + 150.0 * across, BAR_Y], 0.0, 0, 0.6);
    for (i, (icon, name)) in desk.apps.iter().enumerate() {
        let (x, y) = (10.0 + (i / DOWN) as f32 * 150.0, 6.0 + (i % DOWN) as f32 * 137.5);
        if i == desk.chosen {
            c.veil([x, y, 150.0, 135.0], 8.0, ORANGE, 0.28);
            let at = [x, y, x + 150.0, y + 135.0].map(|v| c.px(v));
            c.round_ring(at[0], at[1], at[2], at[3], 8.0 * c.u, 3.0 * c.u, ORANGE);
        }
        c.app_icon(*icon, x + 39.0, y + 6.0, 72.0);
        if let Some(b) = desk.badges.iter().find(|b| b.0 == i) {
            badge(c, x + 110.0, y + 14.0, b.1);
        }
        let lines = c.wrap_px(name, c.px(138.0), SANS, 20.0);
        for (k, l) in lines.iter().take(2).enumerate() {
            c.line(x + 75.0, y + 94.0 + k as f32 * 23.0, 146.0, 20.0, 700, WHITE, l, 1);
        }
    }
}

fn badge(c: &mut Canvas, x: f32, y: f32, n: u32) {
    c.circle(x * c.u, y * c.u, 14.0 * c.u, 0xd02c2c);
    c.line(x, y, 26.0, 18.0, 700, WHITE, &if n > 9 { "9+".to_owned() } else { n.to_string() }, 1);
}

fn bar(c: &mut Canvas, desk: &Desk) {
    c.veil([0.0, BAR_Y, 1920.0, 64.0], 0.0, 0xf3f6f9, 0.96);
    c.block(10.0, BAR_Y + 6.0, 56.0, 52.0, 8.0, 0xf0643c);
    c.app_icon(AppIcon::Mine, 18.0, BAR_Y + 12.0, 40.0);
    let mut x = 82.0;
    if let Some((icon, name)) = desk.open.and_then(|i| desk.apps.get(i)) {
        let font = c.font(21.0, 600, SANS);
        let w = (c.measure(&font, name) as f32 / c.u + 78.0).max(190.0);
        c.block(x, BAR_Y + 6.0, w, 52.0, 8.0, BLUE);
        c.block(x, BAR_Y + 6.0, w, 48.0, 8.0, WHITE);
        c.app_icon(*icon, x + 12.0, BAR_Y + 12.0, 38.0);
        c.line(x + 60.0, BAR_Y + 31.0, w - 70.0, 21.0, 600, INK, name, 0);
        x += w + 14.0;
    }
    // Who waits for an answer.
    for (i, n) in &desk.badges {
        if desk.open != Some(*i) && let Some((icon, _)) = desk.apps.get(*i) {
            c.app_icon(*icon, x + 8.0, BAR_Y + 12.0, 40.0);
            badge(c, x + 48.0, BAR_Y + 17.0, *n);
            x += 70.0;
        }
    }
    let y = BAR_Y + 32.0;
    let wide = |c: &Canvas, s: &str, size: f32| c.measure(&c.font(size, 600, SANS), s) as f32 / c.u;
    let mut x = 1900.0;
    let w = wide(c, &desk.time, 20.0).max(wide(c, &desk.day, 20.0));
    if desk.day.is_empty() {
        c.line(x, y, 200.0, 20.0, 600, INK, &desk.time, 2);
    } else {
        c.line(x, y - 13.0, 200.0, 20.0, 600, INK, &desk.time, 2);
        c.line(x, y + 13.0, 200.0, 20.0, 600, INK, &desk.day, 2);
    }
    x -= if w > 0.0 { w + 28.0 } else { 0.0 };
    c.line(x, y, 260.0, 21.0, 700, INK, &desk.bank, 2);
    x -= wide(c, &desk.bank, 21.0) + 50.0;
    c.app_icon(AppIcon::Bank, x, BAR_Y + 14.0, 36.0);
}

/// What the page says its keys do, one each.
fn foot(page: &Page) -> Vec<String> {
    let of = |s: &[String]| s.iter().filter(|s| !s.is_empty()).cloned().collect();
    if let Some(f) = &page.footer {
        return f.split("   ").map(str::trim).filter(|s| !s.is_empty()).map(str::to_owned).collect();
    }
    if let Some(n) = &page.network {
        return of(&n.hints);
    }
    if let Some(s) = &page.shillow {
        return of(&s.hints);
    }
    if let Some(a) = &page.alley {
        return of(&a.hints);
    }
    let own = page.bank.as_ref().map(|v| &v.hints).or(page.help.as_ref().map(|v| &v.hints)).or(page.chat.as_ref().map(|v| &v.hints)).or(page.hits.as_ref().map(|v| &v.hints)).or(page.ranks.as_ref().map(|v| &v.hints)).or(page.empire.as_ref().map(|v| &v.hints)).or(page.quit.as_ref().map(|v| &v.hints));
    if let Some(h) = own {
        return of(h);
    }
    vec![tr("A  Choose"), tr("B  Back")]
}

fn keys(c: &mut Canvas, hints: &[String]) {
    c.block(0.0, HINT_Y, 1920.0, 44.0, 0.0, 0x17222d);
    let y = HINT_Y + 22.0;
    let font = c.font(20.0, 600, SANS);
    let small = c.font(18.0, 700, SANS);
    // Its buttons, then the words.
    let parts: Vec<(Vec<&str>, String)> = hints.iter().map(|h| {
        let n = h.split_whitespace().take_while(|t| matches!(*t, "A" | "B" | "X" | "Y" | "LB" | "RB" | "LT" | "RT")).count();
        (h.split_whitespace().take(n).collect(), h.split_whitespace().skip(n).collect::<Vec<_>>().join(" "))
    }).collect();
    let cap = |c: &Canvas, k: &str| if k.len() == 1 { 30.0 } else { c.measure(&small, k) as f32 / c.u + 18.0 };
    let wide = |c: &Canvas, p: &(Vec<&str>, String)| p.0.iter().map(|k| cap(c, k) + 8.0).sum::<f32>() + c.measure(&font, &p.1) as f32 / c.u;
    let all: f32 = parts.iter().map(|p| wide(c, p)).sum::<f32>() + 52.0 * parts.len().saturating_sub(1) as f32;
    let mut x = 960.0 - all / 2.0;
    for p in &parts {
        let end = x + wide(c, p) + 52.0;
        for k in &p.0 {
            let w = cap(c, k);
            let (rgb, ink) = match *k {
                "A" => (0x3fae4c, WHITE),
                "B" => (0xd33b3b, WHITE),
                "X" => (0x2f74d0, WHITE),
                "Y" => (0xe0a21a, INK),
                _ => (0xe8edf2, 0x17222d),
            };
            c.block(x, y - 15.0, w, 30.0, if k.len() == 1 { 15.0 } else { 7.0 }, rgb);
            c.line(x + w / 2.0, y, w, 18.0, 700, ink, k, 1);
            x += w + 8.0;
        }
        c.line(x, y, end - x, 20.0, 600, WHITE, &p.1, 0);
        x = end;
    }
}

/// A note over the screen (one app's own notice too) for a few seconds.
pub(super) fn toast(c: &mut Canvas, text: &str, bad: bool, mid: f32, y: f32) {
    let lines = c.wrap_px(text, c.px(640.0), SANS, 23.0);
    let h = 26.0 + 32.0 * lines.len().min(4) as f32;
    c.veil([mid - 356.0, y - 6.0, 712.0, h + 12.0], 14.0, 0, 0.35);
    c.block(mid - 350.0, y, 700.0, h, 10.0, if bad { BAD } else { GOOD });
    for (i, l) in lines.iter().take(4).enumerate() {
        c.line(mid, y + 29.0 + i as f32 * 32.0, 660.0, 23.0, 600, WHITE, l, 1);
    }
}

/// The open app. What is in it is drawn in the box left under its bar.
fn window(c: &mut Canvas, page: &Page, icon: AppIcon, name: &str) {
    let view = wide(page);
    let at: Area = match view {
        Some(_) => [344.0, 24.0, 1552.0, 890.0],
        None => [PANE_AT[0], PANE_AT[1], PANE.0 as f32 + 2.0, PANE.1 as f32 + CAP + 1.0],
    };
    let [x, y, w, h] = at;
    for (grow, cover) in [(14.0, 0.10), (9.0, 0.14), (4.0, 0.2)] {
        c.veil([x - grow, y - grow + 6.0, w + 2.0 * grow, h + 2.0 * grow], 10.0 + grow, 0x04101c, cover);
    }
    c.framed(at, 10.0, 1.0, 0x4a5866, 0xdce9f5);
    c.app_icon(icon, x + 14.0, y + 9.0, 34.0);
    c.line(x + 60.0, y + CAP / 2.0, w - 260.0, 22.0, 600, INK, name, 0);
    // Smaller, larger, away.
    let (cy, right) = (y + CAP / 2.0, x + w - 30.0);
    c.strokes(&[[right - 124.0, cy, right - 110.0, cy]], 2.2, INK);
    let (a, b) = (right - 66.0, right - 52.0);
    c.strokes(&[[a, cy - 7.0, b, cy - 7.0], [b, cy - 7.0, b, cy + 7.0], [b, cy + 7.0, a, cy + 7.0], [a, cy + 7.0, a, cy - 7.0]], 2.2, INK);
    c.strokes(&[[right - 8.0, cy - 7.0, right + 6.0, cy + 7.0], [right - 8.0, cy + 7.0, right + 6.0, cy - 7.0]], 2.2, INK);
    let body = [x + 1.0, y + CAP, w - 2.0, h - CAP - 1.0];
    match view {
        Some(View::Shillow(s)) => shop(c, s, body),
        Some(View::Rows) => rows(c, page, body, icon),
        Some(View::Bank(v)) => wbank::paint(c, v, body),
        Some(View::Help(v)) => whelp::paint(c, v, body),
        Some(View::Tunes(v)) => wtunes::paint(c, v, body),
        Some(View::Chat(v)) => wchat::paint(c, v, body),
        Some(View::Weather(v)) => wweather::paint(c, v, body),
        Some(View::Alley(v)) => walley::paint(c, v, body),
        Some(View::Hits(v)) => whits::paint(c, v, body),
        Some(View::Ranks(v)) => super::ranks::desk(c, v, body),
        Some(View::Empire(v)) => wempire::paint(c, v, body),
        None => pane(c, page, body),
    }
    let line = page.shillow.as_ref().and_then(|s| s.notice.as_ref()).or(page.notice.as_ref());
    if let (Some(line), Some(_)) = (line, wide(page)) {
        toast(c, line, page.notice_refused, x + w / 2.0, y + h - 110.0);
    }
}

enum View<'a> {
    Shillow(&'a shillow::Shillow),
    Rows,
    Bank(&'a super::Bank),
    Help(&'a super::Help),
    Tunes(&'a super::Tunes),
    Chat(&'a super::Chat),
    Weather(&'a super::Network),
    Alley(&'a super::Alley),
    Hits(&'a super::Hits),
    Ranks(&'a super::Ranks),
    Empire(&'a super::empire::Empire),
}

/// The wide look of this page, if it has one.
fn wide(page: &Page) -> Option<View<'_>> {
    if let Some(s) = &page.shillow {
        return Some(View::Shillow(s));
    }
    if let Some(v) = &page.bank {
        return Some(View::Bank(v));
    }
    if let Some(v) = &page.help {
        return Some(View::Help(v));
    }
    if let Some(v) = &page.tunes {
        return Some(View::Tunes(v));
    }
    if let Some(v) = &page.chat {
        return Some(View::Chat(v));
    }
    if let Some(v) = &page.network {
        return Some(View::Weather(v));
    }
    if let Some(v) = &page.alley {
        return Some(View::Alley(v));
    }
    if let Some(v) = &page.hits {
        return Some(View::Hits(v));
    }
    if let Some(v) = &page.ranks {
        return Some(View::Ranks(v));
    }
    if let Some(v) = &page.empire {
        return Some(View::Empire(v));
    }
    // (Another mod's app, the time and saving: the phone's picture.)
    (page.raw.is_none() && page.alarm.is_none() && page.quit.is_none()).then_some(View::Rows)
}

/// White from edge to edge, for an app's page.
pub(super) fn sheet(c: &mut Canvas, [x, y, w, h]: Area, rgb: u32) {
    c.block(x, y, w, h, 9.0, rgb);
    c.block(x, y, w, 30.0, 0.0, rgb);
}

/// The phone's own picture of the page.
fn pane(c: &mut Canvas, page: &Page, [x, y, ..]: Area) {
    let (w, h) = (PANE.0 as f32 * c.u, PANE.1 as f32 * c.u);
    let (w, h) = (w as i32, h as i32);
    // (Another mod's picture comes as it is, 512 across.)
    let from = match &page.raw {
        Some(raw) if raw.len() == RAW.0 * RAW.1 => smaller(raw, w as usize, h as usize),
        _ => super::draw(&Page { desk: None, ..page.clone() }, w as u32, h as u32),
    };
    let (x, y) = (c.px(x), c.px(y));
    for v in 0..h {
        for u in 0..w {
            let p = from[(v * w + u) as usize];
            c.blend(x + u, y + v, u32::from(p[0]) << 16 | u32::from(p[1]) << 8 | u32::from(p[2]), 1.0);
        }
    }
}

/// The size another mod's picture (the casino's) comes in.
const RAW: (usize, usize) = (512, 1024);

/// That picture made `w` x `h`.
fn smaller(from: &[[u8; 4]], w: usize, h: usize) -> Vec<[u8; 4]> {
    // The two it lies between and how near the second is, of 256.
    let axis = |n: usize, of: usize| -> Vec<(usize, usize, u32)> {
        (0..n)
            .map(|i| {
                let s = ((i as f32 + 0.5) * of as f32 / n as f32 - 0.5).max(0.0);
                ((s as usize).min(of - 1), (s as usize + 1).min(of - 1), (s.fract() * 256.0) as u32)
            })
            .collect()
    };
    let (across, down) = (axis(w, RAW.0), axis(h, RAW.1));
    let mut out = Vec::with_capacity(w * h);
    for &(y0, y1, dy) in &down {
        let (a, b) = (&from[y0 * RAW.0..][..RAW.0], &from[y1 * RAW.0..][..RAW.0]);
        for &(x0, x1, dx) in &across {
            let of = |k: usize| {
                let top = u32::from(a[x0][k]) * (256 - dx) + u32::from(a[x1][k]) * dx;
                let low = u32::from(b[x0][k]) * (256 - dx) + u32::from(b[x1][k]) * dx;
                ((top * (256 - dy) + low * dy) >> 16) as u8
            };
            out.push([of(0), of(1), of(2), 255]);
        }
    }
    out
}

/// The casino gives 30 pictures a second and a whole screen takes 0.2 s to
/// draw: what is round its picture is kept, and only that put in anew. The
/// rest of the page is as the last one's or it is all drawn again.
#[derive(Default)]
pub struct Moving {
    kept: Option<(Page, Vec<[u8; 4]>)>,
}

impl Moving {
    pub fn draw(&mut self, page: &Page, width: u32, height: u32) -> Vec<[u8; 4]> {
        let picture = page.raw.as_ref().filter(|r| r.len() == RAW.0 * RAW.1);
        let (Some(raw), Some(desk)) = (picture, &page.desk) else {
            self.kept = None;
            return super::draw(page, width, height);
        };
        let around = Page { raw: None, ..page.clone() };
        if let Some((of, px)) = &self.kept
            && *of == around
            && px.len() == (width * height) as usize
        {
            let mut px = px.clone();
            let u = width as f32 / WIDE.0 as f32;
            let (w, h) = ((PANE.0 as f32 * u) as usize, (PANE.1 as f32 * u) as usize);
            let at = |v: f32| (v * u).round() as usize;
            let (x, y) = (at(PANE_AT[0] + 1.0), at(PANE_AT[1] + CAP));
            for (v, row) in smaller(raw, w, h).chunks_exact(w).enumerate() {
                px[(y + v) * width as usize + x..][..w].copy_from_slice(row);
            }
            return px;
        }
        let px = draw(page, desk, width, height);
        self.kept = Some((around, px.clone()));
        px
    }
}

// ---------------------------------------------------------------------------
// Lists and one thing's page.
// ---------------------------------------------------------------------------

const HEAD: f32 = 84.0;

fn rows(c: &mut Canvas, page: &Page, [x, y, w, h]: Area, icon: AppIcon) {
    c.block(x, y, w, h, 9.0, WHITE);
    c.block(x, y, w, 30.0, 0.0, WHITE);
    let money = if page.money.is_some() { 260.0 } else { 0.0 };
    c.line(x + 26.0, y + 30.0, w - 60.0 - money, 32.0, 700, BLUE, &page.title, 0);
    let mut under = page.back_to.as_ref().map(|t| format!("\u{2039} {t}")).unwrap_or_default();
    if let Some(k) = &page.kicker {
        if !under.is_empty() {
            under.push_str("   \u{b7}   ");
        }
        under.push_str(k);
    }
    c.line(x + 26.0, y + 63.0, w - 60.0 - money, 19.0, 600, GREY, &under, 0);
    if let Some(m) = &page.money {
        c.line(x + w - 26.0, y + 24.0, 240.0, 18.0, 600, GREY, &tr("Your bank"), 2);
        c.line(x + w - 26.0, y + 54.0, 240.0, 27.0, 700, INK, m, 2);
    }
    c.block(x, y + HEAD - 2.0, w, 2.0, 0.0, RULE);
    let (top, bottom) = (y + HEAD, y + h - 12.0);
    let list = page.rows.iter().any(|r| r.kind == RowKind::Item);
    if list {
        // The list, and what is chosen in it beside it.
        let side = 620.0;
        c.block(x, top, side, h - HEAD, 0.0, PALE);
        c.block(x + side, top, 1.5, h - HEAD, 0.0, RULE);
        column(c, page, x + 18.0, side - 36.0, top + 6.0, bottom);
        let at = page.chosen.and_then(|i| page.rows.get(i)).filter(|r| r.kind == RowKind::Item).or_else(|| page.rows.iter().find(|r| r.kind == RowKind::Item));
        if let Some(r) = at {
            beside(c, r, [x + side + 28.0, top + 24.0, w - side - 56.0, bottom - top - 24.0], icon);
        }
        return;
    }
    let photos = page.picture.is_some() || page.picture2.is_some() || page.no_picture.is_some();
    if !photos {
        // A text alone keeps to a width that reads well.
        let wide = 940.0;
        column(c, page, x + (w - wide) / 2.0, wide, top + 14.0, bottom);
        return;
    }
    let left = 800.0;
    let two = page.picture2.is_some();
    let ph = if two { 400.0 } else { 450.0 };
    c.shot(page.picture.as_ref(), [x + 26.0, top + 22.0, left, ph], 8.0, icon);
    if let (None, Some(none)) = (&page.picture, &page.no_picture) {
        c.line(x + 26.0 + left / 2.0, top + ph - 20.0, left - 40.0, 20.0, 600, GREY, none, 1);
    }
    if two {
        c.shot(page.picture2.as_ref(), [x + 26.0, top + 38.0 + ph, left * 0.62, 290.0], 8.0, icon);
        c.line(x + 46.0 + left * 0.62, top + 60.0 + ph, 200.0, 21.0, 600, GREY, &tr("Inside"), 0);
    }
    let from = x + left + 58.0;
    column(c, page, from, x + w - 32.0 - from, top + 14.0, bottom);
}

/// The chosen row, large.
fn beside(c: &mut Canvas, r: &Row, [x, y, w, _h]: Area, icon: AppIcon) {
    let ph = w * 0.5625;
    c.shot(r.thumb.as_ref(), [x, y, w, ph], 8.0, r.face.unwrap_or(icon));
    let mut y = y + ph + 40.0;
    c.line(x, y, w, 38.0, 700, INK, &r.label, 0);
    y += 44.0;
    if let Some(d) = &r.detail {
        y = c.para(x, y - 12.0, w, 22.0, GREY, d, 2) + 34.0;
    }
    if let Some(v) = &r.value {
        c.line(x, y + 8.0, w, if v.len() > 14 { 34.0 } else { 46.0 }, 700, INK, v, 0);
    } else if let Some(t) = &r.tag {
        c.line(x, y + 4.0, w, 28.0, 700, GOOD, t, 0);
    }
}

fn tall(c: &Canvas, r: &Row, w: f32, photos: bool) -> f32 {
    let lines = |size: f32, w: f32| c.lines_of(r.detail.as_deref().unwrap_or(""), w, size).max(1) as f32;
    match r.kind {
        RowKind::Header => 42.0,
        RowKind::Chips => 64.0,
        RowKind::Note => {
            let aside = if r.face.is_some() { 122.0 } else { 0.0 };
            let text = 20.0 + lines(22.0, w - aside) * 30.0 + if r.label.is_empty() { 0.0 } else { 34.0 };
            if r.face.is_some() { text.max(126.0) } else { text }
        }
        RowKind::Button if r.detail.is_some() => 84.0 + 6.0 + lines(19.0, w - 12.0) * 26.0,
        RowKind::Button => 84.0,
        RowKind::Bar => 68.0,
        RowKind::State => 48.0,
        RowKind::Item if photos => 122.0,
        RowKind::Item if r.detail.is_some() || r.face.is_some() => 88.0,
        RowKind::Item => 74.0,
    }
}

/// The page's rows under each other, moved so the chosen one is in view.
fn column(c: &mut Canvas, page: &Page, x: f32, w: f32, top: f32, bottom: f32) {
    let photos = page.rows.iter().any(|r| r.kind == RowKind::Item && r.thumb.is_some());
    let high: Vec<f32> = page.rows.iter().map(|r| tall(c, r, w, photos)).collect();
    let all: f32 = high.iter().sum();
    let room = bottom - top;
    let mut off = 0.0;
    if all > room && let Some(at) = page.chosen.filter(|&i| i < high.len()) {
        let from: f32 = high[..at].iter().sum();
        let next = high.get(at + 1).map_or(0.0, |v| (v / 2.0).min(40.0));
        off = (from + high[at] + next - room).clamp(0.0, all - room).min(from);
    }
    let room_px = (c.px(top), c.px(bottom));
    let clip = std::mem::replace(&mut c.clip, room_px);
    let mut y = top - off;
    for (i, r) in page.rows.iter().enumerate() {
        if y + high[i] > top && y < bottom {
            one(c, r, page.chosen == Some(i), [x, y, w, high[i]], photos);
        }
        y += high[i];
    }
    // How far down the list this is.
    if all > room {
        let (len, at) = (room * room / all, room * off / all);
        c.block(x + w + 7.0, top + at, 6.0, len, 3.0, 0xb3bfca);
    }
    c.clip = clip;
}

fn one(c: &mut Canvas, r: &Row, on: bool, [x, y, w, h]: Area, photos: bool) {
    let mid = y + h / 2.0;
    match r.kind {
        RowKind::Header => c.line(x, y + 26.0, w, 19.0, 700, GREY, &r.label, 0),
        RowKind::Chips => {
            let names: Vec<&str> = r.label.split('\n').collect();
            let font = c.font(20.0, 600, SANS);
            let mut at = x;
            for (i, name) in names.iter().enumerate() {
                let cw = c.measure(&font, name) as f32 / c.u + 34.0;
                let picked = i == r.fill as usize;
                if picked && on {
                    c.block(at - 3.0, y + 7.0, cw + 6.0, 46.0, 23.0, ORANGE);
                }
                c.framed([at, y + 10.0, cw, 40.0], 20.0, 1.5, if picked { BLUE } else { 0xb9c5d0 }, if picked { BLUE } else { WHITE });
                c.line(at + cw / 2.0, y + 30.0, cw, 20.0, 600, if picked { WHITE } else { INK }, name, 1);
                at += cw + 12.0;
            }
        }
        RowKind::Note => {
            let (mut tx, mut ty) = (x, y + 10.0);
            if let Some(face) = r.face {
                c.app_icon(face, x, y + 10.0, 104.0);
                tx += 122.0;
            }
            if !r.label.is_empty() {
                c.line(tx, ty + 15.0, x + w - tx, 24.0, 700, INK, &r.label, 0);
                ty += 34.0;
            }
            c.para(tx, ty, x + w - tx, 22.0, INK, r.detail.as_deref().unwrap_or(""), 60);
        }
        RowKind::State | RowKind::Bar => {
            let ty = y + 23.0;
            if let Some(v) = &r.value {
                c.line(x + w, ty, w * 0.55, 21.0, 700, INK, v, 2);
            }
            c.line(x, ty, w * if r.value.is_some() { 0.5 } else { 1.0 }, 21.0, 400, GREY, &r.label, 0);
            if r.kind == RowKind::Bar {
                c.block(x, y + 44.0, w, 10.0, 5.0, 0xdfe6ec);
                let f = w * r.fill.clamp(0.0, 1.0);
                if f > 1.0 {
                    c.block(x, y + 44.0, f.max(10.0), 10.0, 5.0, BLUE);
                }
            } else {
                c.block(x, y + h - 2.0, w, 1.5, 0.0, RULE);
            }
        }
        RowKind::Button => {
            c.push([x + 8.0, y + 10.0, w - 16.0, 62.0], &r.label, r.value.as_deref(), on, BLUE);
            if let Some(d) = &r.detail {
                c.para(x + 10.0, y + 82.0, w - 12.0, 19.0, GREY, d, 6);
            }
        }
        RowKind::Item => {
            let card = [x, y + 5.0, w, h - 10.0];
            c.framed(card, 8.0, if on { 3.0 } else { 1.0 }, if on { ORANGE } else { RULE }, if on { 0xe2effc } else { WHITE });
            let mut tx = x + 18.0;
            if photos {
                match (&r.thumb, r.face) {
                    (None, Some(face)) => c.app_icon(face, x + 52.0, y + 17.0, 88.0),
                    (None, None) => {}
                    (thumb, _) => c.shot(thumb.as_ref(), [x + 11.0, y + 14.0, 160.0, h - 28.0], 5.0, AppIcon::Homes),
                }
                tx += 172.0;
            } else if let Some(face) = r.face {
                c.app_icon(face, x + 12.0, y + 13.0, h - 26.0);
                tx += h - 18.0;
            }
            let right = x + w - 18.0;
            let value = r.value.as_ref().map(|v| (v, INK, 700)).or(r.tag.as_ref().map(|t| (t, GOOD, 700)));
            let mut room = right - tx;
            if let Some((v, rgb, weight)) = value {
                let vw = (c.measure(&c.font(23.0, weight, SANS), v) as f32 / c.u).min(w * 0.4);
                c.line(right, mid, vw + 4.0, 23.0, weight, rgb, v, 2);
                room -= vw + 16.0;
            }
            match &r.detail {
                Some(d) => {
                    c.line(tx, mid - 15.0, room, 24.0, 700, INK, &r.label, 0);
                    c.line(tx, mid + 17.0, room, 20.0, 400, GREY, d, 0);
                }
                None => c.line(tx, mid, room, 24.0, 700, if r.disabled { GREY } else { INK }, &r.label, 0),
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Shillow.
// ---------------------------------------------------------------------------

fn toned(t: shillow::Tone, plain: u32) -> u32 {
    match t {
        shillow::Tone::Plain => plain,
        shillow::Tone::Good => GOOD,
        shillow::Tone::Bad => BAD,
    }
}

fn photo_or(c: &mut Canvas, photo: &Option<PathBuf>, kind: shillow::Sketch, [x, y, w, h]: Area, r: f32) {
    let at = (c.px(x), c.px(y), c.px(x + w), c.px(y + h));
    if !photo.as_ref().is_some_and(|p| c.picture(p, at.0, at.1, at.2, at.3, r * c.u)) {
        shillow::sketch(c, kind, x, y, w, h);
    }
}

fn shop(c: &mut Canvas, s: &shillow::Shillow, [x, y, w, h]: Area) {
    c.block(x, y, w, h, 9.0, WHITE);
    c.block(x, y, w, 30.0, 0.0, WHITE);
    c.line(x + 26.0, y + 34.0, 160.0, 35.0, 700, BLUE, "Shillow", 0);
    for (i, name) in ["Portfolio", "Homes", "Land"].iter().enumerate() {
        let (tx, on) = (x + 190.0 + i as f32 * 150.0, s.tab == Some(i));
        c.line(tx + 70.0, y + 35.0, 136.0, 24.0, 600, if on { BLUE } else { GREY }, &tr(name), 1);
        if on {
            c.block(tx, y + 65.0, 140.0, 5.0, 0.0, BLUE);
        }
    }
    c.line(x + w - 26.0, y + 35.0, 320.0, 24.0, 700, INK, &format!("{}  {}", tr("Bank"), s.cash), 2);
    c.block(x, y + 70.0, w, 2.0, 0.0, RULE);
    let (top, bottom) = (y + 72.0, y + h - 14.0);
    match &s.view {
        shillow::View::Statement { worth, paid, gain, tone, parts, rows, total, rent } => {
            let (l, wide) = (x + 40.0, w - 80.0);
            c.line(l, top + 34.0, 400.0, 21.0, 600, GREY, &tr("Total worth"), 0);
            c.line(l, top + 80.0, 700.0, 56.0, 700, INK, worth, 0);
            if rows.is_empty() {
                c.line(l, top + 170.0, wide, 26.0, 600, INK, &tr("You don't own any property yet."), 0);
                c.line(l, top + 210.0, wide, 22.0, 400, GREY, &tr("Look under Homes or Land to buy your first."), 0);
                return;
            }
            c.line(l + wide, top + 48.0, 600.0, 22.0, 600, INK, paid, 2);
            c.line(l + wide, top + 82.0, 600.0, 26.0, 700, toned(*tone, INK), gain, 2);
            let mut at = l;
            const PARTS: [u32; 3] = [INK, BLUE, 0xa9b4c0];
            for (i, (share, _)) in parts.iter().enumerate() {
                let pw = wide * share;
                if pw > 2.0 {
                    c.block(at, top + 126.0, pw - 3.0, 22.0, 4.0, PARTS[i]);
                }
                at += pw;
            }
            for (i, (_, words)) in parts.iter().enumerate() {
                c.line([l, l + wide / 2.0, l + wide][i], top + 168.0, 400.0, 19.0, 600, [INK, BLUE, GREY][i], words, [0, 1, 2][i]);
            }
            let cols = [l + wide * 0.62, l + wide * 0.81, l + wide - 14.0];
            for (px, name, align) in [(l + 14.0, "Property", 0), (cols[0], "Paid", 2), (cols[1], "Worth", 2), (cols[2], "Gain", 2)] {
                c.line(px, top + 206.0, 200.0, 19.0, 600, GREY, &tr(name), align);
            }
            c.block(l, top + 222.0, wide, 2.0, 0.0, INK);
            const ROW: f32 = 66.0;
            let from = top + 226.0;
            let fit = ((bottom - 100.0 - from) / ROW) as usize;
            let first = shillow::first(rows.len(), fit, s.chosen);
            for (k, (i, r)) in rows.iter().enumerate().skip(first).take(fit).enumerate() {
                let y = from + k as f32 * ROW;
                if i == s.chosen {
                    c.framed([l - 6.0, y + 1.0, wide + 12.0, ROW - 3.0], 8.0, 3.0, ORANGE, 0xe2effc);
                }
                c.line(l + 14.0, y + 20.0, 500.0, 23.0, 700, INK, &r.name, 0);
                c.line(l + 14.0, y + 46.0, 500.0, 19.0, 400, GREY, &r.state, 0);
                c.line(cols[0], y + 32.0, 220.0, 22.0, 400, GREY, &r.paid, 2);
                c.line(cols[1], y + 32.0, 220.0, 22.0, 700, INK, &r.worth, 2);
                c.line(cols[2], y + 32.0, 220.0, 22.0, 700, toned(r.tone, GREY), &r.gain, 2);
                c.block(l, y + ROW - 1.5, wide, 1.5, 0.0, RULE);
            }
            let y = bottom - 80.0;
            c.block(l, y, wide, 2.0, 0.0, INK);
            c.line(l + 14.0, y + 22.0, 300.0, 22.0, 700, INK, &tr("Total"), 0);
            for (i, t) in total.iter().enumerate() {
                c.line(cols[i], y + 22.0, 220.0, 22.0, 700, if i == 2 { toned(*tone, INK) } else { INK }, t, 2);
            }
            c.line(l + 14.0, y + 56.0, 400.0, 21.0, 600, INK, &tr("Rent to your bank"), 0);
            c.line(cols[2], y + 56.0, 400.0, 21.0, 700, INK, rent, 2);
        }
        shillow::View::Listings(all) => {
            let side = 560.0;
            c.block(x, top, side, bottom + 14.0 - top, 0.0, PALE);
            c.block(x + side, top, 1.5, bottom + 14.0 - top, 0.0, RULE);
            if all.is_empty() {
                c.line(x + 26.0, top + 50.0, side - 40.0, 23.0, 600, INK, &tr("Nothing is for sale here now."), 0);
                return;
            }
            const ROW: f32 = 122.0;
            let fit = ((bottom - top) / ROW) as usize;
            let first = shillow::first(all.len(), fit, s.chosen);
            for (k, (i, l)) in all.iter().enumerate().skip(first).take(fit).enumerate() {
                let (rx, y, on) = (x + 16.0, top + 12.0 + k as f32 * ROW, i == s.chosen);
                c.framed([rx, y, side - 32.0, ROW - 10.0], 8.0, if on { 3.0 } else { 1.0 }, if on { ORANGE } else { RULE }, if on { 0xe2effc } else { WHITE });
                photo_or(c, &l.photo, l.sketch, [rx + 11.0, y + 10.0, 164.0, ROW - 30.0], 5.0);
                let (tx, tw) = (rx + 192.0, side - 240.0);
                c.line(tx, y + 24.0, tw, 23.0, 600, INK, &l.name, 0);
                c.line(tx, y + 55.0, tw, 26.0, 700, INK, &l.price, 0);
                c.line(tx, y + 87.0, tw, 19.0, 400, GREY, &l.line, 0);
            }
            if let Some(l) = all.get(s.chosen) {
                let (dx, dw) = (x + side + 28.0, w - side - 56.0);
                let ph = dw * 0.5625;
                photo_or(c, &l.photo, l.sketch, [dx, top + 22.0, dw, ph], 8.0);
                let y = top + ph + 60.0;
                c.line(dx, y, dw, 38.0, 700, INK, &l.name, 0);
                c.line(dx, y + 40.0, dw, 23.0, 400, GREY, &l.line, 0);
                c.line(dx, y + 92.0, dw * 0.6, 50.0, 700, INK, &l.price, 0);
                c.line(dx + dw, y + 96.0, dw * 0.38, 25.0, 700, toned(l.tone, GREY), &l.change, 2);
            }
        }
        shillow::View::Property { photo, sketch, name, value, worth, tone, facts, buttons } => {
            let left = 860.0;
            photo_or(c, photo, *sketch, [x + 26.0, top + 22.0, left, 484.0], 8.0);
            c.line(x + 26.0, top + 548.0, left * 0.6, 38.0, 700, INK, name, 0);
            c.line(x + 26.0, top + 606.0, left * 0.6, 50.0, 700, INK, value, 0);
            if worth.len() > 1 {
                let (lo, hi) = worth.iter().fold((f32::MAX, f32::MIN), |m, v| (m.0.min(*v), m.1.max(*v)));
                let at = |i: usize| (x + 566.0 + 310.0 * i as f32 / (worth.len() - 1) as f32, top + 640.0 - 100.0 * (worth[i] - lo) / (hi - lo).max(1.0));
                let lines: Vec<[f32; 4]> = (1..worth.len()).map(|i| [at(i - 1).0, at(i - 1).1, at(i).0, at(i).1]).collect();
                c.strokes(&lines, 5.0, toned(*tone, BLUE));
            }
            let (rx, rw) = (x + left + 66.0, w - left - 104.0);
            for (i, (what, value, tone)) in facts.iter().enumerate() {
                let y = top + 22.0 + i as f32 * 54.0;
                c.line(rx, y + 26.0, rw * 0.5, 21.0, 400, GREY, what, 0);
                c.line(rx + rw, y + 26.0, rw * 0.5, 22.0, 700, toned(*tone, INK), value, 2);
                c.block(rx, y + 52.0, rw, 1.5, 0.0, RULE);
            }
            let from = top + 22.0 + facts.len() as f32 * 54.0 + 26.0;
            let step = ((bottom - from) / buttons.len().max(1) as f32).min(82.0);
            for (i, b) in buttons.iter().enumerate() {
                c.push([rx, from + i as f32 * step, rw, step - 18.0], b, None, i == s.chosen, BLUE);
            }
        }
    }
}
