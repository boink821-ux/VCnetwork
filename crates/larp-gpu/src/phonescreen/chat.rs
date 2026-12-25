//! The Crew app's texts: the friends, then one thread of bubbles with the
//! replies he can send. Logical phone units (320 wide), as network.rs.
use super::network::{self, AppIcon, PINK};
use super::{Canvas, SANS};
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side { Mine, Theirs, Note }

#[derive(Clone, Debug, PartialEq)]
pub struct Bubble {
    pub side: Side,
    pub text: String,
    pub sticker: Option<AppIcon>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ChatRow {
    pub name: String,
    pub photo: Option<PathBuf>,
    pub status: String,
    pub near: bool,
    pub last: String,
    pub unread: u32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Chat {
    pub rows: Vec<ChatRow>,
    pub chosen: usize,
    /// The thread of the chosen one; else the list.
    pub thread: bool,
    pub bubbles: Vec<Bubble>,
    pub replies: Vec<String>,
    pub reply: usize,
    pub hints: [String; 2],
}

const NIGHT: u32 = 0x0c0f14;
const PANEL: u32 = 0x181e26;
const WHITE: u32 = 0xf2f5f7;
const SOFT: u32 = 0xa7b1ba;
const MINT: u32 = 0x6fe0a8;
const PAPER: u32 = 0xffffff;
const HEAD: u32 = 0xf4f4f7;
const INK: u32 = 0x111318;
const GREY: u32 = 0x5d6470;
const LINE: u32 = 0xd9dbe1;
const BLUE: u32 = 0x0a6cf0;
const THEIRS: u32 = 0xe7e8ed;
const RED: u32 = 0xff2d55;

const SIZE: f32 = 14.;
const STEP: f32 = 18.;
/// The widest text in a bubble.
const WIDE: f32 = 196.;
const STICKER: f32 = 17.;

/// The point at a bubble's foot, on its right; mirrored for the other side.
const TAIL: [[f32; 2]; 12] = [[-13., 0.], [-9., -0.6], [-6., -2.4], [-2.8, -0.9], [0.4, -0.1], [4.6, 0.], [2.4, -2.1], [0.9, -4.8], [0.1, -8.2], [0., -13.], [-13., -13.], [-13., 0.]];

impl Canvas {
    fn tail(&mut self, x: f32, y: f32, left: bool, rgb: u32) {
        let u = self.u;
        let inside = |px: f32, py: f32| {
            let mut odd = false;
            for w in TAIL.windows(2) {
                let ([x0, y0], [x1, y1]) = (w[0], w[1]);
                if (y0 > py) != (y1 > py) && px < (x1 - x0) * (py - y0) / (y1 - y0) + x0 {
                    odd = !odd;
                }
            }
            odd
        };
        let from = if left { x - 5. } else { x - 13. };
        for j in (y - 13.) as i32 * u as i32 - 2..=((y + 1.) * u) as i32 {
            for i in (from * u) as i32 - 1..=((from + 19.) * u) as i32 {
                let n = (0..16).filter(|k| {
                    let px = (i as f32 + ((k % 4) as f32 + 0.5) / 4.) / u - x;
                    let py = (j as f32 + ((k / 4) as f32 + 0.5) / 4.) / u - y;
                    inside(if left { -px } else { px }, py)
                }).count();
                if n > 0 {
                    self.blend(i, j, rgb, n as f32 / 16.);
                }
            }
        }
    }

    /// A round portrait, or the first letter of the name.
    fn portrait(&mut self, row: &ChatRow, x: f32, y: f32, side: f32) {
        let (x0, y0) = (self.px(x), self.px(y));
        let n = self.px(side);
        let done = row.photo.as_ref().is_some_and(|p| self.picture(p, x0, y0, x0 + n, y0 + n, n as f32 / 2.));
        if !done {
            self.block(x, y, side, side, side / 2., PINK);
            let first: String = row.name.chars().take(1).collect();
            self.print(x + side / 2., y + side * 0.2, side, side * 0.45, 700, PAPER, &first, 1);
        }
    }

    pub(super) fn count(&mut self, x: f32, y: f32, n: u32) {
        self.block(x, y, 20., 20., 10., RED);
        self.print(x + 10., y + 2.5, 18., 12., 700, PAPER, &n.min(9).to_string(), 1);
    }
}

pub(super) fn paint(c: &mut Canvas, v: &Chat) {
    if v.thread { thread(c, v) } else { list(c, v) }
}

fn list(c: &mut Canvas, v: &Chat) {
    c.block(0., 0., 320., 640., 0., NIGHT);
    // (The title's room goes to the portrait's with eight.)
    c.print(18., if v.rows.len() > 6 { 14. } else { 30. }, 200., 21., 700, WHITE, &larp_i18n::tr("Messages"), 0);
    if let Some(row) = v.rows.get(v.chosen) {
        // (Smaller with more than five, to leave them room.)
        let (top, side, name) = if v.rows.len() > 7 { (40., 66., 108.) } else if v.rows.len() > 6 { (54., 74., 132.) } else if v.rows.len() > 5 { (62., 92., 160.) } else { (78., 128., 224.) };
        c.block(156. - side / 2., top, side + 8., side + 8., side / 2. + 4., PINK);
        c.portrait(row, 160. - side / 2., top + 4., side);
        c.print(160., name + if v.rows.len() > 5 { 8. } else { 0. }, 280., 21., 700, WHITE, &row.name, 1);
        c.print(160., name + if v.rows.len() > 5 { 33. } else { 28. }, 280., 13., 600, if row.near { PINK } else if matches!(row.status.as_str(), "Blocked" | "Mad at you" | "In the hospital") { RED } else { MINT }, &row.status, 1);
    }
    for (i, row) in v.rows.iter().enumerate() {
        // (Closer together from the fourth contact on.)
        let (y, up) = if v.rows.len() > 7 { (162. + i as f32 * 54., 9.5) } else if v.rows.len() > 6 { (186. + i as f32 * 58., 7.5) } else if v.rows.len() > 5 { (218. + i as f32 * 62., 6.) } else if v.rows.len() > 3 { (284. + i as f32 * 62., 6.) } else { (290. + i as f32 * 78., 0.) };
        if i == v.chosen {
            c.block(12., y, 296., 72. - 2. * up, 15., PINK);
            c.block(14.4, y + 2.4, 291.2, 67.2 - 2. * up, 13., PANEL);
        }
        let (y, side) = (y - up, 50. - up);
        c.portrait(row, 25. + up / 2., y + 11. + up / 2., side);
        c.print(88., y + 15., 170., 15.5, 700, WHITE, &row.name, 0);
        c.print(88., y + 37., if row.unread > 0 { 172. } else { 200. }, 13., 500, SOFT, &row.last, 0);
        if row.unread > 0 {
            c.count(274., y + 26., row.unread);
        }
    }
    c.print(18., 600., 140., 13., 600, SOFT, &v.hints[0], 0);
    c.print(302., 600., 130., 13., 600, SOFT, &v.hints[1], 2);
}

fn thread(c: &mut Canvas, v: &Chat) {
    c.block(0., 0., 320., 640., 0., PAPER);
    let n = v.replies.len() as f32;
    // (Closer together where there are many.)
    let (step, tall) = if v.replies.len() > 5 { (32., 28.) } else { (40., 35.) };
    let foot = if v.replies.is_empty() { 530. } else { 590. - n * step - 26. };
    // The newest at the bottom, as many as fit whole.
    let wide = c.px(WIDE);
    let mut y = foot - 10.;
    for (k, b) in v.bubbles.iter().enumerate().rev() {
        if b.side == Side::Note {
            y -= 20.;
            if y < 104. { break; }
            c.print(160., y + 2., 290., 11.5, 600, GREY, &b.text, 1);
            y -= 7.;
            continue;
        }
        let lines = c.wrap_px(&b.text, wide, SANS, SIZE);
        let font = c.font(SIZE, 500, SANS);
        let widths: Vec<f32> = lines.iter().map(|l| c.measure(&font, l) as f32 / c.u).collect();
        let tail_room = widths.last().copied().unwrap_or(0.);
        // The sticker after the last word, or on a line of its own.
        let own = b.sticker.is_some() && tail_room + STICKER + 5. > WIDE;
        let rows = lines.len() as f32 + f32::from(u8::from(own));
        let mut w = widths.iter().copied().fold(0., f32::max);
        if b.sticker.is_some() && !own {
            w = w.max(tail_room + STICKER + 5.);
        }
        let (w, h) = (w + 26., rows * STEP + 14.);
        y -= h;
        if y < 100. { break; }
        let mine = b.side == Side::Mine;
        let (fill, ink) = if mine { (BLUE, PAPER) } else { (THEIRS, INK) };
        let x = if mine { 306. - w } else { 14. };
        c.block(x, y, w, h, 16., fill);
        // (Only the last of a run has the point.)
        if v.bubbles.get(k + 1).is_none_or(|next| next.side != b.side) {
            c.tail(if mine { x + w } else { x }, y + h, !mine, fill);
        }
        for (i, line) in lines.iter().enumerate() {
            c.print(x + 13., y + 7. + i as f32 * STEP, WIDE + 4., SIZE, 500, ink, line, 0);
        }
        if let Some(p) = b.sticker.and_then(network::picture) {
            let (sx, sy) = if own { (x + 13., rows - 1.) } else { (x + 13. + tail_room + 5., rows - 1.) };
            c.icon(p, sx, y + 7. + sy * STEP, STICKER);
        }
        y -= 6.;
    }
    // The head, over whatever is there.
    c.block(0., 0., 320., 94., 0., HEAD);
    c.block(0., 94., 320., 1., 0., LINE);
    c.strokes(&[[24., 40., 16., 48.], [16., 48., 24., 56.]], 3., BLUE);
    if let Some(row) = v.rows.get(v.chosen) {
        c.portrait(row, 137., 10., 46.);
        c.print(160., 58., 200., 13.5, 700, INK, &row.name, 1);
        c.print(160., 75., 200., 11., 600, GREY, &row.status, 1);
    }
    c.block(0., foot, 320., 1., 0., LINE);
    if v.replies.is_empty() {
        c.print(160., foot + 14., 290., 13.5, 600, GREY, &larp_i18n::tr("You blocked this contact."), 1);
        c.print(160., foot + 33., 290., 13.5, 600, GREY, &larp_i18n::tr("You can't text or call each other."), 1);
        c.print(302., 603., 130., 12.5, 600, GREY, &v.hints[1], 2);
        return;
    }
    c.print(18., foot + 7., 100., 11., 700, GREY, &larp_i18n::tr("Reply"), 0);
    for (i, r) in v.replies.iter().enumerate() {
        let y = foot + 26. + i as f32 * step;
        if i == v.reply {
            c.block(12., y, 296., tall, 11., BLUE);
            c.block(14.2, y + 2.2, 291.6, tall - 4.4, 9., 0xe3f0ff);
        } else {
            c.block(12., y, 296., tall, 11., 0xf1f2f5);
        }
        c.print(26., y + tall / 2. - 8.5, 268., 14., 600, INK, r, 0);
    }
    c.print(18., 603., 140., 12.5, 600, GREY, &v.hints[0], 0);
    c.print(302., 603., 130., 12.5, 600, GREY, &v.hints[1], 2);
}
