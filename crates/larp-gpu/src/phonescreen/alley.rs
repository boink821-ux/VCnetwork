//! Silk Alley: what he has to sell, who wants some, and the deal under way;
//! and the cartel's list, in the same look.
//! Logical phone units (320 wide), as network.rs.
use super::{AppIcon, Canvas, SANS};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Line {
    pub name: String,
    pub under: String,
    pub right: String,
    /// A switch at its right: on or off.
    pub on: Option<bool>,
    pub dot: u32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Order {
    /// What was written, his own (true) at the right.
    pub said: Vec<(bool, String)>,
    pub want: String,
    pub pay: String,
    pub place: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Alley {
    pub icon: Option<AppIcon>,
    pub title: String,
    /// Said where the list has nothing.
    pub empty: [String; 2],
    pub notice: Option<String>,
    pub tabs: [String; 2],
    pub tab: usize,
    pub note: String,
    pub lines: Vec<Line>,
    pub chosen: usize,
    pub order: Option<Order>,
    pub acts: Vec<String>,
    pub hints: [String; 2],
}

const NIGHT: u32 = 0x07120f;
const PANEL: u32 = 0x10211c;
const EDGE: u32 = 0x5fe08a;
const WHITE: u32 = 0xf2f7f4;
const SOFT: u32 = 0x9db5aa;
const DIM: u32 = 0x2a3d36;

pub(super) fn paint(c: &mut Canvas, a: &Alley) {
    c.block(0., 0., 320., 640., 0., NIGHT);
    if let Some(p) = a.icon.and_then(super::network::picture) {
        c.icon(p, 16., 27., 40.);
    }
    if let Some(o) = &a.order {
        order(c, a, o);
    } else {
        list(c, a);
    }
    c.print(18., 608., 190., 13., 600, SOFT, &a.hints[0], 0);
    c.print(302., 608., 90., 13., 600, SOFT, &a.hints[1], 2);
    if let Some(line) = &a.notice {
        c.toast(line);
    }
}

fn ring(c: &mut Canvas, x: f32, y: f32, w: f32, h: f32, on: bool) {
    if on {
        c.block(x - 2.5, y - 2.5, w + 5., h + 5., 15.5, EDGE);
    }
    c.block(x, y, w, h, 13., PANEL);
}

fn list(c: &mut Canvas, a: &Alley) {
    let tabs = !a.tabs[0].is_empty();
    c.print(66., 27., 230., 21., 700, WHITE, &a.title, 0);
    c.print(66., 52., 236., 12.5, 600, SOFT, &a.note, 0);
    if tabs {
        c.block(16., 82., 288., 36., 18., PANEL);
    for (i, t) in a.tabs.iter().enumerate() {
        let x = 16. + i as f32 * 144.;
        if i == a.tab {
            c.block(x + 3., 85., 138., 30., 15., EDGE);
        }
        c.print(x + 72., 91., 130., 15., 700, if i == a.tab { NIGHT } else { SOFT }, t, 1);
    }
    }
    let mut y = if tabs { 130. } else { 84. };
    if a.lines.is_empty() {
        c.print(160., 250., 280., 17., 700, WHITE, &a.empty[0], 1);
        c.print(160., 278., 290., 14., 600, SOFT, &a.empty[1], 1);
    }
    for (i, l) in a.lines.iter().enumerate() {
        ring(c, 16., y, 288., 58., i == a.chosen);
        c.block(28., y + 21., 16., 16., 8., l.dot);
        c.print(56., y + 9., 150., 17., 700, WHITE, &l.name, 0);
        c.print(56., y + 33., 175., 13., 600, SOFT, &l.under, 0);
        match l.on {
            Some(on) => {
                c.block(250., y + 18., 42., 23., 11.5, if on { EDGE } else { DIM });
                c.block(if on { 271. } else { 252. }, y + 20., 19., 19., 9.5, WHITE);
            }
            None => c.print(292., y + 19., 80., 17., 700, EDGE, &l.right, 2),
        }
        y += 66.;
    }
}

fn order(c: &mut Canvas, a: &Alley, o: &Order) {
    c.print(66., 27., 236., 20., 700, WHITE, &a.title, 0);
    c.print(66., 52., 236., 12.5, 600, SOFT, "Silk Alley", 0);
    let mut y = 86.;
    for (mine, t) in &o.said {
        let lines = c.wrap_px(t, c.px(196.), SANS, 16.);
        let tall = lines.len() as f32 * 20. + 18.;
        let w = 224.;
        let x = if *mine { 304. - w } else { 16. };
        c.block(x, y, w, tall, 15., if *mine { 0x1f7a56 } else { PANEL });
        for (k, l) in lines.iter().enumerate() {
            c.print(x + 13., y + 8. + k as f32 * 20., 204., 16., 600, WHITE, l, 0);
        }
        y += tall + 8.;
    }
    let y = 352.;
    c.block(16., y, 288., 104., 15., PANEL);
    for (i, (n, v)) in [(larp_i18n::tr("Wants"), &o.want), (larp_i18n::tr("Pays"), &o.pay), (larp_i18n::tr("Where"), &o.place)].iter().enumerate() {
        let y = y + 11. + i as f32 * 29.;
        c.print(30., y, 70., 15., 600, SOFT, &n, 0);
        c.print(290., y, 190., 16., 700, if i == 1 { EDGE } else { WHITE }, v, 2);
    }
    for (i, t) in a.acts.iter().enumerate() {
        let y = 470. + i as f32 * 56.;
        let on = i == a.chosen;
        c.block(16., y, 288., 46., 14., if on { EDGE } else { PANEL });
        c.print(160., y + 12., 270., 17., 700, if on { NIGHT } else { WHITE }, t, 1);
    }
}
