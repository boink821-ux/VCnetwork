//! The Empire: one drug operation a screen, its photo behind one big number
//! (the owner's choice of three looks, 2026-12-23). Logical phone units (320
//! wide).
use super::Canvas;
use std::path::PathBuf;

/// How things stand at an operation.
#[derive(Clone, Debug, PartialEq)]
pub enum Stand {
    /// Its price.
    ForSale(String),
    /// Not sold to him yet: why.
    Locked(String),
    /// Bought; so many of its gang still to be taught, of so many.
    Lesson { left: u32, of: u32 },
    Runs { stock: u32, cap: u32, supplies: u32, supply_cap: u32, worth: String },
}

/// A thing to do: its name, its price or state, and whether it is only told.
#[derive(Clone, Debug, PartialEq)]
pub struct Act { pub name: String, pub price: String, pub off: bool }

#[derive(Clone, Debug, PartialEq)]
pub struct Empire {
    pub name: String,
    /// Under the name.
    pub line: String,
    pub photo: Option<PathBuf>,
    pub stand: Stand,
    /// The words that go with it: beside the big number, and the two ends of
    /// the lowest line.
    pub words: [String; 3],
    /// Which of how many this is.
    pub at: (usize, usize),
    pub acts: Vec<Act>,
    /// Among those that can be done.
    pub chosen: usize,
    pub hints: [String; 2],
    pub notice: Option<String>,
}

const DEEP: u32 = 0x06222b;
const FOAM: u32 = 0xf2fbf7;
const SEA: u32 = 0x9fd4cf;
const CORAL: u32 = 0xff7a59;
const REEF: u32 = 0x17434d;

/// One figure for each of the gang: struck out when he has been taught.
fn heads(c: &mut Canvas, left: u32, of: u32, x: f32, y: f32, w: f32) {
    let step = w / of.max(1) as f32;
    let u = c.u;
    for k in 0..of {
        let done = k < of - left.min(of);
        let (cx, ink) = (x + (k as f32 + 0.5) * step, if done { 0x3d6a73 } else { FOAM });
        c.circle(cx * u, (y + 8.) * u, 6.5 * u, ink);
        c.block(cx - 10., y + 17., 20., 16., 7., ink);
        c.block(cx - 10., y + 26., 20., 7., 0., ink);
        if done { c.strokes(&[[cx - 11., y + 2., cx + 11., y + 32.]], 3., CORAL); }
    }
}

pub(super) fn paint(c: &mut Canvas, e: &Empire) {
    c.block(0., 0., 320., 640., 0., DEEP);
    let (w, h) = (c.w, c.px(400.));
    if let Some(p) = &e.photo { c.picture(p, 0, 0, w, h, 0.); }
    for y in 0..h {
        let k = y as f32 / h as f32;
        let cover = (0.18 + 0.82 * ((k - 0.34) / 0.6).clamp(0., 1.)).max(0.7 * (1. - k * 4.2).max(0.));
        for x in 0..w { c.blend(x, y, DEEP, cover); }
    }
    let of = e.at.1.max(1);
    let wide = (284. - 6. * (of as f32 - 1.)) / of as f32;
    if of > 1 {
        for i in 0..of { c.block(18. + i as f32 * (wide + 6.), 22., wide, 4., 2., if i == e.at.0 { FOAM } else { 0x4d7a80 }); }
    }
    c.print(18., 36., 284., 24., 700, FOAM, &e.name, 0);
    c.print(18., 67., 284., 14., 600, FOAM, &e.line, 0);
    match &e.stand {
        Stand::Runs { stock, cap, supplies, worth, .. } => {
            c.print(18., 196., 180., 104., 700, FOAM, &stock.to_string(), 0);
            c.print(20., 312., 180., 17., 700, SEA, &e.words[0], 0);
            c.print(302., 288., 130., 25., 700, CORAL, worth, 2);
            c.block(18., 346., 284., 12., 6., REEF);
            if *stock > 0 { c.block(18., 346., (284. * (*stock as f32 / (*cap).max(1) as f32).min(1.)).max(12.), 12., 6., CORAL); }
            c.print(18., 368., 150., 14., 600, if *supplies == 0 { CORAL } else { SEA }, &e.words[1], 0);
            c.print(302., 368., 132., 14., 600, SEA, &e.words[2], 2);
        }
        Stand::Lesson { left, of } => {
            c.print(18., 168., 120., 104., 700, FOAM, &left.to_string(), 0);
            c.print(20., 284., 284., 17., 700, CORAL, &e.words[0], 0);
            heads(c, *left, *of, 12., 318., 296.);
            c.print(18., 368., 284., 14., 600, SEA, &e.words[1], 0);
        }
        Stand::ForSale(price) => {
            c.print(18., 268., 284., 46., 700, FOAM, price, 0);
            c.print(20., 326., 284., 17., 700, SEA, &e.words[0], 0);
            c.print(20., 352., 284., 14., 600, SEA, &e.words[1], 0);
        }
        Stand::Locked(why) => {
            c.print(18., 292., 284., 24., 700, FOAM, why, 0);
            c.print(20., 326., 284., 17., 700, SEA, &e.words[0], 0);
        }
    }
    let step = if e.acts.len() > 5 { 200. / e.acts.len() as f32 } else { 39. };
    let tall = (step - 2.).min(36.);
    // Those that can be done come first: the cursor is on one of them.
    for (i, a) in e.acts.iter().enumerate() {
        let (y, on) = (402. + i as f32 * step, i == e.chosen && !a.off);
        if on { c.block(10., y, 300., tall, 8., FOAM); }
        let size = if step < 36. { 15.5 } else { 17. };
        let ink = |plain: u32| if on { DEEP } else if a.off { SEA } else { plain };
        let ty = y + (tall - size * 1.2) / 2.;
        c.print(20., ty, 180., size, 700, ink(FOAM), &a.name, 0);
        c.print(300., ty, 100., size - 1., 700, ink(CORAL), &a.price, 2);
    }
    c.print(18., 612., 170., 13., 600, SEA, &e.hints[0], 0);
    c.print(302., 612., 120., 13., 600, SEA, &e.hints[1], 2);
    if let Some(line) = &e.notice {
        c.block(14., 92., 292., 38., 10., FOAM);
        c.print(160., 101., 272., 15., 700, DEEP, line, 1);
    }
}
