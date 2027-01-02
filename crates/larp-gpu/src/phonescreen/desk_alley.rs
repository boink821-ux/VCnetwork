//! Silk Alley on the computer's screen (desk.rs): its window's inside. What
//! is chosen moves as on the phone (alleypage.rs), and the lines are the
//! phone's own, larger, with the chosen one beside them.
use super::super::{Alley, AlleyOrder, Canvas, SANS, alley::{lines, picture}};
use super::{Area, GREY, INK, RULE, WHITE, sheet, toast};
use larp_i18n::tr;

const GREEN: u32 = 0x26733a;
const PAPER: u32 = 0xf3f4f2;
const HEAD: f32 = 96.0;
const TABS: f32 = 54.0;
/// The left part, where there is a list and the chosen one beside it.
const SIDE: f32 = 960.0;

pub(super) fn paint(c: &mut Canvas, a: &Alley, area: Area) {
    let [x, y, w, h] = area;
    sheet(c, area, PAPER);
    c.block(x, y, w, HEAD, 0.0, WHITE);
    c.circle((x + 58.0) * c.u, (y + 48.0) * c.u, 31.0 * c.u, GREEN);
    c.line(x + 58.0, y + 47.0, 50.0, 36.0, 700, WHITE, "S", 1);
    let (tx, ty, tw) = (c.px(x + 106.0), c.px(y + 10.0), c.px(700.0));
    c.text(tx, ty, 42.0, 400, "Georgia", GREEN, &a.title, tw, 0);
    c.line(x + 107.0, y + 75.0, 700.0, 20.0, 600, GREY, &a.sub, 0);
    c.line(x + w - 28.0, y + 30.0, 500.0, 21.0, 600, GREY, &a.worth[0], 2);
    c.line(x + w - 28.0, y + 64.0, 500.0, 31.0, 700, 0x9a6700, &a.worth[1], 2);
    c.block(x, y + HEAD, w, TABS, 0.0, GREEN);
    for (i, t) in a.tabs.iter().enumerate() {
        let tx = x + i as f32 * 320.0;
        if i == a.tab {
            c.block(tx, y + HEAD + 4.0, 320.0, TABS - 4.0, 0.0, PAPER);
        }
        c.line(tx + 160.0, y + HEAD + 28.0, 290.0, 23.0, 700, if i == a.tab { GREEN } else { WHITE }, t, 1);
    }
    let top = y + HEAD + TABS;
    let body = [x, top, w, h - HEAD - TABS];
    if let Some(o) = &a.order {
        order(c, a, o, body);
    } else if a.lines.is_empty() {
        c.line(x + w / 2.0, top + 270.0, w - 80.0, 32.0, 700, INK, &a.empty[0], 1);
        c.line(x + w / 2.0, top + 318.0, w - 80.0, 23.0, 400, GREY, &a.empty[1], 1);
    } else {
        lines(c, a, [x + 28.0, top + 22.0, SIDE - 64.0, body[3] - 40.0], 1.55);
        beside(c, a, body);
    }
    if let Some(line) = &a.notice {
        toast(c, line, false, x + w / 2.0, y + h - 110.0);
    }
}

/// What A does here: the page's own words.
fn does(c: &mut Canvas, x: f32, y: f32, w: f32, hint: &str) {
    let mut tx = x;
    let words = match hint.strip_prefix("A  ") {
        Some(rest) => {
            c.block(x, y - 16.0, 32.0, 32.0, 16.0, 0x3fae4c);
            c.line(x + 16.0, y, 32.0, 19.0, 700, WHITE, "A", 1);
            tx += 44.0;
            rest
        }
        None => hint,
    };
    c.line(tx, y, x + w - tx, 22.0, 600, INK, words, 0);
}

/// The one he looks at, or the chosen one, large, and what he can do.
fn beside(c: &mut Canvas, a: &Alley, [x, y, w, h]: Area) {
    c.block(x + SIDE, y, w - SIDE, h - 9.0, 0.0, WHITE);
    c.block(x + SIDE, y + h - 40.0, w - SIDE, 40.0, 9.0, WHITE);
    c.block(x + SIDE, y + h - 9.0, 40.0, 9.0, 0.0, WHITE);
    c.block(x + SIDE, y, 1.5, h, 0.0, RULE);
    let (dx, dw) = (x + SIDE + 28.0, w - SIDE - 56.0);
    let mut ry = y + 24.0;
    if let Some(l) = a.head.as_ref().or_else(|| a.lines.get(a.chosen).filter(|l| l.pic.is_some())) {
        if let Some(p) = &l.pic {
            picture(c, p, dx, ry, dw, 300.0);
        }
        c.line(dx, ry + 338.0, dw, 36.0, 700, GREEN, &l.name, 0);
        c.line(dx, ry + 384.0, dw, 27.0, 700, INK, &l.under, 0);
        c.line(dx, ry + 424.0, dw, 21.0, 400, GREY, &l.third, 0);
        ry += 452.0;
    } else if !a.reviews.is_empty() {
        c.line(dx, ry + 16.0, dw, 24.0, 700, INK, &tr("Buyer reviews"), 0);
        ry += 46.0;
        for r in &a.reviews {
            let n = c.lines_of(r, dw - 20.0, 21.0).min(2) as f32;
            c.block(dx, ry, 4.0, n * 28.6, 0.0, 0xa9cdb1);
            c.para(dx + 18.0, ry, dw - 20.0, 21.0, GREY, r, 2);
            ry += n * 28.6 + 16.0;
        }
    }
    c.block(dx, ry, dw, 1.5, 0.0, RULE);
    does(c, dx, ry + 36.0, dw, &a.hints[0]);
}

/// What was written, and what he can answer.
fn order(c: &mut Canvas, a: &Alley, o: &AlleyOrder, [x, y, w, h]: Area) {
    const TEXT: f32 = 24.0;
    let (lx, ly, lw, lh) = (x + 24.0, y + 24.0, 880.0, h - 48.0);
    c.framed([lx, ly, lw, lh], 8.0, 1.0, RULE, WHITE);
    let said: Vec<(bool, Vec<String>)> = o.said.iter().map(|(mine, t)| (*mine, c.wrap_px(t, c.px(500.0), SANS, TEXT))).collect();
    let tall = |l: &[String]| l.len() as f32 * 33.0 + 26.0;
    // (The newest stay in view.)
    let mut from = said.len();
    let mut left = lh - 34.0;
    while from > 0 && left >= tall(&said[from - 1].1) {
        from -= 1;
        left -= tall(&said[from].1) + 14.0;
    }
    let font = c.font(TEXT, 600, SANS);
    let mut by = ly + 24.0;
    for (mine, lines) in &said[from..] {
        let bw = lines.iter().map(|l| c.measure(&font, l)).max().unwrap_or(0) as f32 / c.u + 44.0;
        let bx = if *mine { lx + lw - 24.0 - bw } else { lx + 24.0 };
        c.block(bx, by, bw, tall(lines), 16.0, if *mine { GREEN } else { 0xe9ece8 });
        for (k, l) in lines.iter().enumerate() {
            c.line(bx + 22.0, by + 29.0 + k as f32 * 33.0, bw - 30.0, TEXT, 600, if *mine { WHITE } else { INK }, l, 0);
        }
        by += tall(lines) + 14.0;
    }
    let (rx, rw) = (lx + lw + 32.0, w - lw - 88.0);
    c.framed([rx, ly, rw, 252.0], 8.0, 1.0, RULE, WHITE);
    for (i, (n, v)) in [(tr("Wants"), &o.want), (tr("Pays"), &o.pay), (tr("Where"), &o.place)].iter().enumerate() {
        let ry = ly + 6.0 + i as f32 * 80.0;
        c.line(rx + 24.0, ry + 40.0, 110.0, 22.0, 400, GREY, n, 0);
        c.line(rx + rw - 24.0, ry + 40.0, rw - 170.0, if i == 1 { 34.0 } else { 24.0 }, 700, if i == 1 { GREEN } else { INK }, v, 2);
        if i < 2 {
            c.block(rx + 24.0, ry + 79.0, rw - 48.0, 1.5, 0.0, RULE);
        }
    }
    for (i, t) in a.acts.iter().enumerate() {
        c.push([rx + 7.0, ly + 288.0 + i as f32 * 90.0, rw - 14.0, 68.0], t, None, i == a.chosen, GREEN);
    }
}
