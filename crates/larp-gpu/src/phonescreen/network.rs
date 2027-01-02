//! The home of VC Network: its apps in a grid and a card about the chosen
//! one. Logical phone units (320 wide), as alarm.rs. Also what this and
//! shillow.rs share: smooth strokes, for the icons and the graphs.
use super::{Canvas, SANS};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppIcon { Shillow, Market, Homes, Mine, Business, Underworld, Crew, Casino, Weather, Lawyer, WxNormal, WxSunny, WxClear, WxCloudy, WxOvercast, WxFoggy, WxRain, WxStorm, WxHurricane, Bank, Dock, Messages, EmKiss, EmEyes, EmHeart, EmLips, EmLaugh, EmBeer, WxDynamic, WxHaarp, Wait, RealTime, Help, Alley, Quit, Garage, Hits, Ranks, Settings, Police, Drinks, Terminal }

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Network {
    /// Empty: "VC Network", "Your bank".
    pub title: String,
    pub label: String,
    pub cash: String,
    pub apps: Vec<(AppIcon, String)>,
    pub chosen: usize,
    /// The card: name, a figure, a line about it, how the figure changed and
    /// whether that is good.
    pub card: [String; 3],
    pub change: Option<(String, bool)>,
    pub hints: [String; 2],
    pub notice: Option<String>,
    /// A red count on an app: its place, how many.
    pub badges: Vec<(usize, u32)>,
    /// A bar under the card, and whether it is the chosen one (no app is then).
    pub bar: Option<(String, bool)>,
}

pub(super) const PINK: u32 = 0xff6f8f;
const NIGHT: u32 = 0x0c0f14;
const PANEL: u32 = 0x181e26;
const WHITE: u32 = 0xf2f5f7;
const SOFT: u32 = 0xa7b1ba;

type Seg = [f32; 4];

fn from_line(px: f32, py: f32, [x0, y0, x1, y1]: Seg) -> f32 {
    let (dx, dy) = (x1 - x0, y1 - y0);
    let n = dx * dx + dy * dy;
    let t = if n > 0. { (((px - x0) * dx + (py - y0) * dy) / n).clamp(0., 1.) } else { 0. };
    (px - x0 - t * dx).hypot(py - y0 - t * dy)
}

/// The badge at (u, v) of the unit circle: a white "VC" on a sunset.
pub(super) fn mark(u: f32, v: f32) -> [f32; 3] {
    // On a 256 x 256 drawing.
    const HALF: f32 = 12.5;
    let (x, y) = (128. + u * 126., 128. + v * 126.);
    if [[52., 84., 92., 172.], [92., 172., 128., 92.]].iter().any(|&s| from_line(x, y, s) < HALF) {
        return [255.; 3];
    }
    // The C: a ring open to the right, with round ends.
    let (dx, dy) = (x - 169.5, y - 128.);
    let open = dx > 0. && dy.abs() < dx * (30. / 33.5);
    if (dx.hypot(dy) - 45.).abs() < HALF && !open || (dx - 33.5).hypot(dy.abs() - 30.) < HALF {
        return [255.; 3];
    }
    const SKY: [(f32, [f32; 3]); 3] = [(0., [106., 44., 240.]), (0.48, [255., 47., 135.]), (1., [255., 176., 46.])];
    let t = (((u + 1.) * 0.175 + (v + 1.) * 0.5) / 1.1225).clamp(0., 1.);
    let k = usize::from(t > SKY[1].0);
    let ((a, from), (b, to)) = (SKY[k], SKY[k + 1]);
    std::array::from_fn(|i| from[i] + (to[i] - from[i]) * (t - a) / (b - a))
}

impl Canvas {
    /// Lines with round ends, `wide` across, all in units.
    pub(super) fn strokes(&mut self, all: &[Seg], wide: f32, rgb: u32) {
        let u = self.u;
        let all: Vec<Seg> = all.iter().map(|s| s.map(|v| v * u)).collect();
        let half = wide * u / 2.;
        let edge = |f: fn(f32, f32) -> f32, a: usize, b: usize, start: f32| all.iter().fold(start, |m, s| f(m, f(s[a], s[b])));
        if all.is_empty() {
            return;
        }
        let (x0, x1) = (edge(f32::min, 0, 2, f32::MAX) - half - 1., edge(f32::max, 0, 2, f32::MIN) + half + 1.);
        let (y0, y1) = (edge(f32::min, 1, 3, f32::MAX) - half - 1., edge(f32::max, 1, 3, f32::MIN) + half + 1.);
        for y in y0 as i32..=y1 as i32 {
            for x in x0 as i32..=x1 as i32 {
                let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                let d = all.iter().map(|&s| from_line(px, py, s)).fold(f32::MAX, f32::min);
                self.blend(x, y, rgb, half - d + 0.5);
            }
        }
    }

    /// A square picture of [`SIDE`] made smaller, each pixel the mean of what
    /// it covers.
    pub(super) fn icon(&mut self, rgba: &[u8], x: f32, y: f32, side: f32) {
        let (x0, y0, n) = (self.px(x), self.px(y), self.px(side).max(1));
        let part = |i: i32| (i as usize * SIDE / n as usize, ((i as usize + 1) * SIDE).div_ceil(n as usize).min(SIDE));
        for v in 0..n {
            for u in 0..n {
                let ((a, b), (t, e)) = (part(u), part(v));
                let mut sum = [0u32; 4];
                for sy in t..e {
                    for p in rgba[(sy * SIDE + a) * 4..(sy * SIDE + b) * 4].chunks_exact(4) {
                        let w = u32::from(p[3]);
                        (0..3).for_each(|i| sum[i] += u32::from(p[i]) * w);
                        sum[3] += w;
                    }
                }
                if sum[3] > 0 {
                    let rgb = sum[..3].iter().fold(0, |all, s| all << 8 | s / sum[3]);
                    self.blend(x0 + u, y0 + v, rgb, sum[3] as f32 / (255 * (b - a) * (e - t)) as f32);
                }
            }
        }
    }

    pub(super) fn block(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, rgb: u32) {
        let (x0, y0, x1, y1) = (self.px(x), self.px(y), self.px(x + w), self.px(y + h));
        self.round_rect(x0, y0, x1, y1, r * self.u, rgb);
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn print(&mut self, x: f32, y: f32, w: f32, size: f32, weight: i32, rgb: u32, line: &str, align: u8) {
        let (x, y, w) = (self.px(x), self.px(y), self.px(w));
        self.text(x, y, size, weight, SANS, rgb, line, w, align);
    }

    /// A line over the foot of the page for a few seconds.
    pub(super) fn toast(&mut self, line: &str) {
        self.block(14., 540., 292., 38., 10., PINK);
        self.print(160., 549., 272., 15., 700, NIGHT, line, 1);
    }
}

/// A side of the icons' pictures.
const SIDE: usize = 172;

/// Its picture, RGBA (drawn for this app: white shapes on a sunset).
pub(super) fn picture(icon: AppIcon) -> Option<&'static [u8]> {
    use std::sync::OnceLock;
    static ALL: [OnceLock<Option<Vec<u8>>>; 48] = [const { OnceLock::new() }; 48];
    ALL[icon as usize].get_or_init(|| {
        let bytes: &[u8] = match icon {
            AppIcon::Shillow => include_bytes!("icons/shillow.png"),
            AppIcon::Market => include_bytes!("icons/market.png"),
            AppIcon::Homes => include_bytes!("icons/homes.png"),
            AppIcon::Garage => include_bytes!("icons/garage.png"),
            AppIcon::Mine => include_bytes!("icons/mine.png"),
            AppIcon::Business => include_bytes!("icons/business.png"),
            AppIcon::Underworld => include_bytes!("icons/underworld.png"),
            AppIcon::Crew => include_bytes!("icons/crew.png"),
            AppIcon::Casino => include_bytes!("icons/casino.png"),
            AppIcon::Weather => include_bytes!("icons/weather.png"),
            AppIcon::Dock => include_bytes!("icons/dock.png"),
            AppIcon::Messages => include_bytes!("icons/messages.png"),
            AppIcon::EmKiss => include_bytes!("icons/em_kiss.png"),
            AppIcon::EmEyes => include_bytes!("icons/em_eyes.png"),
            AppIcon::EmHeart => include_bytes!("icons/em_heart.png"),
            AppIcon::EmLips => include_bytes!("icons/em_lips.png"),
            AppIcon::EmLaugh => include_bytes!("icons/em_laugh.png"),
            AppIcon::EmBeer => include_bytes!("icons/em_beer.png"),
            AppIcon::Bank => include_bytes!("icons/bank.png"),
            AppIcon::Lawyer => include_bytes!("icons/lawyer.png"),
            AppIcon::WxNormal => include_bytes!("icons/wx_normal.png"),
            AppIcon::WxHaarp => include_bytes!("icons/wx_haarp.png"),
            AppIcon::Quit => include_bytes!("icons/quit.png"),
            AppIcon::RealTime => include_bytes!("icons/realtime.png"),
            AppIcon::Wait => include_bytes!("icons/wait.png"),
            AppIcon::Help => include_bytes!("icons/help.png"),
            AppIcon::Settings => include_bytes!("icons/settings.png"),
            AppIcon::Police => include_bytes!("icons/police.png"),
            AppIcon::Drinks => include_bytes!("icons/drinks.png"),
            AppIcon::Terminal => include_bytes!("icons/terminal.png"),
            AppIcon::Alley => include_bytes!("icons/alley.png"),
            AppIcon::Ranks => include_bytes!("icons/ranks.png"),
            AppIcon::Hits => include_bytes!("icons/hits.png"),
            AppIcon::WxDynamic => include_bytes!("icons/wx_dynamic.png"),
            AppIcon::WxSunny => include_bytes!("icons/wx_sunny.png"),
            AppIcon::WxClear => include_bytes!("icons/wx_clear.png"),
            AppIcon::WxCloudy => include_bytes!("icons/wx_cloudy.png"),
            AppIcon::WxOvercast => include_bytes!("icons/wx_overcast.png"),
            AppIcon::WxFoggy => include_bytes!("icons/wx_foggy.png"),
            AppIcon::WxRain => include_bytes!("icons/wx_rain.png"),
            AppIcon::WxStorm => include_bytes!("icons/wx_storm.png"),
            AppIcon::WxHurricane => include_bytes!("icons/wx_hurricane.png"),
        };
        super::super::png::icon_rgba(bytes).filter(|p| (p.0 as usize, p.1 as usize) == (SIDE, SIDE)).map(|p| p.2)
    }).as_deref()
}

#[test]
fn every_app_has_its_picture() {
    use AppIcon::*;
    for icon in [Terminal, Settings, Police, Drinks, Shillow, Market, Garage, Homes, Mine, Business, Underworld, Crew, Casino, Weather, Lawyer, WxNormal, WxSunny, WxClear, WxCloudy, WxOvercast, WxFoggy, WxRain, WxStorm, WxHurricane, Bank, Dock, Messages, EmKiss, EmEyes, EmHeart, EmLips, EmLaugh, EmBeer, WxDynamic, WxHaarp, Wait, RealTime, Help, Alley, Quit, Hits, Ranks] {
        let p = picture(icon).unwrap_or_else(|| panic!("{icon:?}"));
        // A clear corner, a full middle.
        assert_eq!((p.len(), p[3], p[(SIDE / 2 * SIDE + SIDE / 2) * 4 + 3]), (SIDE * SIDE * 4, 0, 255));
    }
}

/// Tiles to a row.
pub const ACROSS: usize = 3;

pub(super) fn paint(c: &mut Canvas, n: &Network) {
    c.block(0., 0., 320., 640., 0., NIGHT);
    // The badge, then the name.
    let (cx, cy, r) = (34. * c.u, 45. * c.u, 18. * c.u);
    for y in (cy - r) as i32 - 1..=(cy + r) as i32 + 1 {
        for x in (cx - r) as i32 - 1..=(cx + r) as i32 + 1 {
            let (mut sum, mut n) = ([0f32; 3], 0f32);
            for k in 0..16 {
                let (u, v) = ((x as f32 + ((k % 4) as f32 + 0.5) / 4. - cx) / r, (y as f32 + ((k / 4) as f32 + 0.5) / 4. - cy) / r);
                if u * u + v * v <= 1. {
                    let m = mark(u, v);
                    (0..3).for_each(|i| sum[i] += m[i]);
                    n += 1.;
                }
            }
            if n > 0. {
                let rgb = sum.iter().fold(0, |all, s| all << 8 | (s / n).round() as u32);
                c.blend(x, y, rgb, n / 16.);
            }
        }
    }
    c.print(61., 32., 150., 20.5, 700, WHITE, if n.title.is_empty() { "VC Network" } else { &n.title }, 0);
    c.print(304., 27., 90., 11.5, 600, SOFT, if n.label.is_empty() { "Your bank" } else { &n.label }, 2);
    c.print(304., 41., 110., 15., 700, WHITE, &n.cash, 2);
    for (i, (icon, name)) in n.apps.iter().enumerate() {
        // (A fifth row: all of them lower.)
        let (step, less) = if n.apps.len() > 4 * ACROSS { (77., 17.) } else { (95., 0.) };
        let (x, y) = (12. + (i % ACROSS) as f32 * 100., 76. + (i / ACROSS) as f32 * step);
        if i == n.chosen && !n.bar.as_ref().is_some_and(|b| b.1) {
            c.block(x, y, 96., 92. - less, 15., PINK);
            c.block(x + 2.5, y + 2.5, 91., 87. - less, 12.5, PANEL);
        }
        let side = if less > 0. { 43. } else { 54. };
        if let Some(p) = picture(*icon) {
            c.icon(p, x + 48. - side / 2., y + 7., side);
        }
        c.print(x + 48., y + 11. + side - less * 0.06, 90., 13., 600, WHITE, name, 1);
        if let Some(b) = n.badges.iter().find(|b| b.0 == i) {
            c.count(x + 63., y + 2., b.1);
        }
    }
    // (Under the fifth row.)
    let y = if n.apps.len() > 4 * ACROSS { if n.bar.is_some() { 470. } else { 474. } } else { 466. };
    c.block(16., y, 288., 62., 13., PANEL);
    c.print(29., y + 10., 170., 16., 700, WHITE, &n.card[0], 0);
    c.print(291., y + 10., 110., 16., 700, WHITE, &n.card[1], 2);
    let room = if n.change.is_some() { 190. } else { 262. };
    c.print(29., y + 34., room, 13.5, 600, SOFT, &n.card[2], 0);
    if let Some((line, good)) = &n.change {
        c.print(291., y + 34., 70., 13.5, 600, if *good { 0x7cc0ff } else { 0xffa566 }, line, 2);
    }
    if let Some((name, on)) = &n.bar {
        if *on {
            c.block(16., 543., 288., 44., 14., PINK);
        }
        c.block(18.5, 545.5, 283., 39., 12., PANEL);
        if let Some(p) = picture(AppIcon::Quit) {
            c.icon(p, 97., 552.5, 25.);
        }
        c.print(131., 555., 165., 15., 700, WHITE, name, 0);
    }
    c.print(18., 600., 130., 13., 600, SOFT, &n.hints[0], 0);
    c.print(302., 600., 130., 13., 600, SOFT, &n.hints[1], 2);
    if let Some(line) = &n.notice {
        c.toast(line);
    }
}
