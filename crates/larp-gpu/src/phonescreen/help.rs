//! The Help app: what each app of the network does, step by step, for a
//! player who never saw it. Logical phone units (320 wide), as network.rs.
use super::{AppIcon, Canvas, SANS};

#[derive(Clone, Debug, PartialEq)]
pub struct Topic {
    pub icon: AppIcon,
    pub name: String,
    pub about: String,
}

/// One topic, open.
#[derive(Clone, Debug, PartialEq)]
pub struct Lesson {
    pub icon: AppIcon,
    pub name: String,
    pub about: String,
    pub steps: Vec<String>,
    /// Good to know; empty: none.
    pub tip: String,
    /// Which page of how many this topic has.
    pub page: (usize, usize),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Help {
    pub topics: Vec<Topic>,
    pub chosen: usize,
    pub open: Option<Lesson>,
    pub hints: [String; 2],
}

const NIGHT: u32 = 0x0c0f14;
const PANEL: u32 = 0x181e26;
const WHITE: u32 = 0xf2f5f7;
const SOFT: u32 = 0xa7b1ba;
const PINK: u32 = 0xff6f8f;
const BLUE: u32 = 0x4db3ff;
const ROW: f32 = 62.;
const SHOWN: usize = 8;

fn picture(c: &mut Canvas, icon: AppIcon, x: f32, y: f32, side: f32) {
    if let Some(p) = super::network::picture(icon) {
        c.icon(p, x, y, side);
    }
}

pub(super) fn paint(c: &mut Canvas, h: &Help) {
    c.block(0., 0., 320., 640., 0., NIGHT);
    match &h.open {
        Some(l) => lesson(c, l),
        None => list(c, h),
    }
    c.print(18., 608., 170., 13., 600, SOFT, &h.hints[0], 0);
    c.print(302., 608., 100., 13., 600, SOFT, &h.hints[1], 2);
}

fn list(c: &mut Canvas, h: &Help) {
    picture(c, AppIcon::Help, 16., 27., 40.);
    c.print(66., 27., 230., 21., 700, WHITE, &larp_i18n::tr("Help"), 0);
    c.print(66., 52., 230., 12.5, 600, SOFT, &larp_i18n::tr("Pick one to see how it works"), 0);
    let first = h.chosen.saturating_sub(SHOWN - 2).min(h.topics.len().saturating_sub(SHOWN));
    for (i, t) in h.topics.iter().enumerate().skip(first).take(SHOWN) {
        let y = 84. + (i - first) as f32 * ROW;
        if i == h.chosen {
            c.block(12., y, 292., ROW - 6., 14., PINK);
            c.block(14.5, y + 2.5, 287., ROW - 11., 11.5, PANEL);
        } else {
            c.block(12., y, 292., ROW - 6., 14., 0x12171d);
        }
        picture(c, t.icon, 22., y + 9., 38.);
        c.print(71., y + 9., 220., 15.5, 700, WHITE, &t.name, 0);
        c.print(71., y + 31., 222., 12.5, 600, SOFT, &t.about, 0);
    }
    if h.topics.len() > SHOWN {
        let (all, n) = (SHOWN as f32 * ROW - 6., h.topics.len() as f32);
        c.block(310., 84., 3., all, 1.5, PANEL);
        c.block(310., 84. + all * first as f32 / n, 3., all * SHOWN as f32 / n, 1.5, SOFT);
    }
}

fn lesson(c: &mut Canvas, l: &Lesson) {
    picture(c, l.icon, 16., 27., 48.);
    c.print(76., 28., 228., 21., 700, WHITE, &l.name, 0);
    c.print(76., 54., 228., 12.5, 600, SOFT, &l.about, 0);
    let mut y = 92.;
    for (i, step) in l.steps.iter().enumerate() {
        let lines = c.wrap_px(step, c.px(226.), SANS, 18.);
        let tall = lines.len() as f32 * 23. + 21.;
        c.block(16., y, 288., tall, 13., PANEL);
        c.block(26., y + 9.5, 25., 25., 12.5, PINK);
        c.print(38.5, y + 13.5, 24., 15., 700, NIGHT, &(i + 1).to_string(), 1);
        for (k, line) in lines.iter().enumerate() {
            c.print(62., y + 10. + k as f32 * 23., 236., 18., 600, WHITE, line, 0);
        }
        y += tall + 7.;
    }
    if !l.tip.is_empty() {
        let lines = c.wrap_px(&l.tip, c.px(258.), SANS, 15.5);
        c.block(16., y + 5., 3., lines.len() as f32 * 20.5 + 22., 1.5, BLUE);
        c.print(28., y + 3., 200., 13.5, 700, BLUE, &larp_i18n::tr("Good to know"), 0);
        for (k, line) in lines.iter().enumerate() {
            c.print(28., y + 23. + k as f32 * 20.5, 274., 15.5, 600, SOFT, line, 0);
        }
    }
    if l.page.1 > 1 {
        let wide = l.page.1 as f32 * 14. - 6.;
        for i in 0..l.page.1 {
            c.block(160. - wide / 2. + i as f32 * 14., 588., 8., 8., 4., if i == l.page.0 { WHITE } else { 0x3a4450 });
        }
    }
}
