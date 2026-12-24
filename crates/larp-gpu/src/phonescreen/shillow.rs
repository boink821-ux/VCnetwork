//! Shillow's pages: a portfolio statement in black on white (the player's
//! choice of three looks, 2026-12-22). Logical phone units (320 wide).
use super::Canvas;
use std::path::PathBuf;

/// What is drawn for a property until it has a photo.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Sketch { #[default] House, Flats, Tower, Trailer, Lot }

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tone { #[default] Plain, Good, Bad }

#[derive(Clone, Debug, PartialEq)]
pub struct Holding { pub name: String, pub state: String, pub paid: String, pub worth: String, pub gain: String, pub tone: Tone }

#[derive(Clone, Debug, PartialEq)]
pub struct Listing { pub name: String, pub line: String, pub price: String, pub change: String, pub tone: Tone, pub photo: Option<PathBuf>, pub sketch: Sketch }

#[derive(Clone, Debug, PartialEq)]
pub enum View {
    Statement { worth: String, paid: String, gain: String, tone: Tone, /** Rented, empty, land: shares and words. */ parts: [(f32, String); 3], rows: Vec<Holding>, total: [String; 3], rent: String },
    Listings(Vec<Listing>),
    Property { photo: Option<PathBuf>, sketch: Sketch, name: String, value: String, worth: Vec<f32>, tone: Tone, facts: Vec<(String, String, Tone)>, buttons: Vec<String> },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Shillow {
    pub cash: String,
    /// Portfolio, Homes, Land; none of them on a property's page.
    pub tab: Option<usize>,
    pub view: View,
    pub chosen: usize,
    pub hints: [String; 3],
    pub notice: Option<String>,
}

const WHITE: u32 = 0xffffff;
const INK: u32 = 0x111418;
const GREY: u32 = 0x555d66;
const RULE: u32 = 0xc9ced4;
const BLUE: u32 = 0x1d4e89;
const RUST: u32 = 0xb4480f;
const MARK: u32 = 0xffe9a8;

fn toned(t: Tone, plain: u32) -> u32 {
    match t { Tone::Plain => plain, Tone::Good => BLUE, Tone::Bad => RUST }
}

/// The first of `n` rows shown when `fit` fit and `at` is chosen.
fn first(n: usize, fit: usize, at: usize) -> usize {
    (at + 1).saturating_sub(fit).min(n.saturating_sub(fit))
}

fn sketch(c: &mut Canvas, kind: Sketch, x: f32, y: f32, w: f32, h: f32) {
    let mut b = |x0: f32, y0: f32, x1: f32, y1: f32, rgb: u32| c.block(x + x0 * w, y + y0 * h, (x1 - x0) * w, (y1 - y0) * h, 0., rgb);
    b(0., 0., 1., 1., 0xdfe7ee);
    b(0., 0.8, 1., 1., 0xb9c4bd);
    let (wall, glass) = (0x8b98a5, 0xeef3f7);
    match kind {
        Sketch::House => {
            for i in 0..8 {
                let k = i as f32;
                b(0.24 + 0.02 * (7. - k), 0.22 + 0.03 * k, 0.76 - 0.02 * (7. - k), 0.25 + 0.03 * k + 0.004, INK);
            }
            b(0.29, 0.46, 0.71, 0.82, wall);
            b(0.46, 0.58, 0.55, 0.82, INK);
            b(0.34, 0.56, 0.42, 0.68, glass);
            b(0.59, 0.56, 0.67, 0.68, glass);
        }
        Sketch::Flats => {
            b(0.24, 0.2, 0.76, 0.82, wall);
            b(0.22, 0.17, 0.78, 0.22, INK);
            for i in 0..12 {
                let (col, row) = ((i % 4) as f32, (i / 4) as f32);
                b(0.29 + col * 0.115, 0.29 + row * 0.17, 0.365 + col * 0.115, 0.38 + row * 0.17, glass);
            }
        }
        Sketch::Tower => {
            b(0.28, 0.34, 0.48, 0.82, 0xa9b4c0);
            b(0.48, 0.1, 0.72, 0.82, wall);
            for i in 0..8 {
                let k = i as f32 * 0.08;
                b(0.51, 0.15 + k, 0.69, 0.185 + k, glass);
                if i < 5 { b(0.31, 0.4 + k, 0.45, 0.435 + k, glass); }
            }
        }
        Sketch::Trailer => {
            b(0.18, 0.4, 0.82, 0.74, wall);
            b(0.18, 0.6, 0.82, 0.64, INK);
            b(0.25, 0.46, 0.36, 0.56, glass);
            b(0.62, 0.46, 0.75, 0.56, glass);
            b(0.46, 0.46, 0.54, 0.76, INK);
            b(0.24, 0.74, 0.31, 0.82, INK);
            b(0.68, 0.74, 0.75, 0.82, INK);
        }
        Sketch::Lot => {
            b(0., 0.6, 1., 1., 0xb9c4bd);
            b(0.2, 0.74, 0.8, 0.9, 0xa9b4c0);
            b(0.6, 0.3, 0.625, 0.78, INK);
            b(0.48, 0.24, 0.76, 0.48, WHITE);
            b(0.48, 0.24, 0.76, 0.32, BLUE);
        }
    }
}

fn shown(c: &mut Canvas, photo: &Option<PathBuf>, kind: Sketch, x: f32, y: f32, w: f32, h: f32) {
    let at = (c.px(x), c.px(y), c.px(x + w), c.px(y + h));
    if !photo.as_ref().is_some_and(|p| c.picture(p, at.0, at.1, at.2, at.3, 0.)) {
        sketch(c, kind, x, y, w, h);
    }
}

pub(super) fn paint(c: &mut Canvas, s: &Shillow) {
    c.block(0., 0., 320., 640., 0., WHITE);
    c.print(18., 27., 120., 18., 700, INK, "Shillow", 0);
    c.print(302., 30., 150., 14., 600, GREY, &format!("Bank {}", s.cash), 2);
    if let Some(tab) = s.tab {
        for (i, name) in ["Portfolio", "Homes", "Land"].iter().enumerate() {
            let x = 18. + i as f32 * 96.;
            c.print(x + 46., 57., 88., 14.5, if i == tab { 700 } else { 600 }, if i == tab { INK } else { GREY }, name, 1);
            if i == tab { c.block(x, 78., 92., 5., 0., INK); }
        }
        c.block(18., 81., 284., 2., 0., INK);
    } else {
        c.block(18., 55., 284., 2.5, 0., INK);
    }
    match &s.view {
        View::Statement { worth, paid, gain, tone, parts, rows, total, rent } => {
            c.print(18., 91., 200., 13., 600, GREY, "Total worth", 0);
            c.print(18., 103., 284., 33., 600, INK, worth, 0);
            if rows.is_empty() {
                c.print(18., 160., 284., 16., 600, INK, "You don't own any property yet.", 0);
                c.print(18., 184., 284., 14., 600, GREY, "Look under Homes or Land to buy your first.", 0);
            } else {
                c.print(18., 149., 130., 13., 600, INK, paid, 0);
                c.print(302., 149., 150., 13., 700, toned(*tone, INK), gain, 2);
                let mut x = 18.;
                for (i, (share, _)) in parts.iter().enumerate() {
                    let w = 284. * share;
                    if w > 1. { c.block(x, 170., w - 1.5, 17., 0., [INK, BLUE, 0xa9b4c0][i]); }
                    x += w;
                }
                for (i, (_, words)) in parts.iter().enumerate() {
                    c.print([18., 160., 302.][i], 191., 94., 11.5, 600, [INK, BLUE, GREY][i], words, [0, 1, 2][i]);
                }
                for (x, name, align) in [(18., "Property", 0), (190., "Paid", 2), (248., "Worth", 2), (300., "Gain", 2)] {
                    c.print(x, 215., 90., 11.5, 600, GREY, name, align);
                }
                c.block(18., 231., 284., 1.2, 0., INK);
                const FIT: usize = 6;
                let from = first(rows.len(), FIT, s.chosen);
                for (k, (i, h)) in rows.iter().enumerate().skip(from).take(FIT).enumerate() {
                    let y = 233. + k as f32 * 43.;
                    if i == s.chosen { c.block(14., y, 292., 42., 0., MARK); }
                    c.print(18., y + 5., 120., 13.5, 700, INK, &h.name, 0);
                    c.print(18., y + 22., 122., 11.5, 600, GREY, &h.state, 0);
                    c.print(190., y + 6., 52., 12.5, 400, GREY, &h.paid, 2);
                    c.print(248., y + 6., 56., 12.5, 700, INK, &h.worth, 2);
                    c.print(300., y + 6., 48., 12.5, 600, toned(h.tone, GREY), &h.gain, 2);
                    c.block(18., y + 42., 284., 1., 0., RULE);
                }
                let y = 233. + rows.len().min(FIT) as f32 * 43. + 7.;
                c.print(18., y, 100., 13., 700, INK, "Total", 0);
                c.print(190., y, 60., 12.5, 700, INK, &total[0], 2);
                c.print(248., y, 58., 12.5, 700, INK, &total[1], 2);
                c.print(300., y, 48., 12.5, 700, toned(*tone, INK), &total[2], 2);
                c.block(18., y + 24., 284., 2.5, 0., INK);
                c.print(18., y + 33., 170., 13.5, 600, INK, "Rent to your bank", 0);
                c.print(302., y + 33., 120., 13.5, 700, INK, rent, 2);
            }
        }
        View::Listings(rows) => {
            const FIT: usize = 7;
            let from = first(rows.len(), FIT, s.chosen);
            for (k, (i, l)) in rows.iter().enumerate().skip(from).take(FIT).enumerate() {
                let y = 88. + k as f32 * 69.;
                if i == s.chosen { c.block(8., y, 304., 68., 0., MARK); }
                shown(c, &l.photo, l.sketch, 18., y + 7., 76., 54.);
                c.print(104., y + 14., 120., 15., 700, INK, &l.name, 0);
                c.print(104., y + 35., 120., 12.5, 600, GREY, &l.line, 0);
                c.print(302., y + 14., 78., 15., 700, INK, &l.price, 2);
                c.print(302., y + 35., 78., 12.5, 600, toned(l.tone, GREY), &l.change, 2);
                c.block(18., y + 68., 284., 1., 0., RULE);
            }
            if rows.is_empty() {
                c.print(18., 100., 284., 16., 600, INK, "Nothing is for sale here now.", 0);
            }
        }
        View::Property { photo, sketch, name, value, worth, tone, facts, buttons } => {
            shown(c, photo, *sketch, 18., 66., 284., 128.);
            c.print(18., 202., 284., 16., 700, INK, name, 0);
            c.print(18., 221., 184., 31., 600, INK, value, 0);
            if worth.len() > 1 {
                let (lo, hi) = worth.iter().fold((f32::MAX, f32::MIN), |m, v| (m.0.min(*v), m.1.max(*v)));
                let at = |i: usize| (206. + 94. * i as f32 / (worth.len() - 1) as f32, 254. - 34. * (worth[i] - lo) / (hi - lo).max(1.));
                let lines: Vec<[f32; 4]> = (1..worth.len()).map(|i| [at(i - 1).0, at(i - 1).1, at(i).0, at(i).1]).collect();
                c.strokes(&lines, 2.6, toned(*tone, INK));
            }
            for (i, (what, value, tone)) in facts.iter().enumerate() {
                let y = 266. + i as f32 * 29.;
                c.print(18., y + 5., 175., 13.5, 600, GREY, what, 0);
                c.print(302., y + 5., 130., 13.5, 700, toned(*tone, INK), value, 2);
                c.block(18., y + 28., 284., 1., 0., RULE);
            }
            let y0 = 266. + facts.len() as f32 * 29. + 10.;
            for (i, b) in buttons.iter().enumerate() {
                let (y, on) = (y0 + i as f32 * 46., i == s.chosen);
                c.block(18., y, 284., 41., 0., INK);
                if !on { c.block(20., y + 2., 280., 37., 0., WHITE); }
                c.print(160., y + 11., 260., 15.5, 700, if on { WHITE } else { INK }, b, 1);
            }
        }
    }
    c.block(18., 590., 284., 1., 0., RULE);
    c.print(18., 600., 90., 12.5, 600, GREY, &s.hints[0], 0);
    c.print(160., 600., 110., 12.5, 600, GREY, &s.hints[1], 1);
    c.print(302., 600., 90., 12.5, 600, GREY, &s.hints[2], 2);
    if let Some(line) = &s.notice {
        c.toast(line);
    }
}
