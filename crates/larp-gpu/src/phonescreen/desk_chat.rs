//! Messages on the computer's screen (desk.rs): everybody at the left, the
//! texts in the middle, what he can answer at the right.
use super::super::chat::{Bubble, Chat, ChatRow, Side};
use super::super::{Canvas, SANS, network};
use super::{Area, BAD, GREY, INK, ORANGE, PALE, RULE, WHITE, sheet};
use larp_i18n::tr;

const GREEN: u32 = 0x22a559;
/// The green for words on a light ground.
const DEEP: u32 = 0x147a3e;
const TINT: u32 = 0xe0f4e7;
const THEIRS: u32 = 0xe9edf1;
const HEAD: f32 = 84.0;
const LIST: f32 = 430.0;
const ASIDE: f32 = 410.0;
/// Text of a bubble, its lines' step, and its sticker.
const SIZE: f32 = 23.0;
const STEP: f32 = 31.0;
const STICKER: f32 = 28.0;

pub(super) fn paint(c: &mut Canvas, v: &Chat, area: Area) {
    let [x, y, w, h] = area;
    sheet(c, area, WHITE);
    people(c, v, [x, y, LIST, h]);
    c.block(x + LIST, y, 1.5, h, 0.0, RULE);
    let Some(row) = v.rows.get(v.chosen) else { return };
    let left = x + LIST + 1.5;
    if !v.thread {
        return card(c, row, &v.hints[0], [left, y, w - LIST - 1.5, h]);
    }
    let mid = w - LIST - ASIDE - 3.0;
    texts(c, &v.bubbles, [left, y + HEAD, mid, h - HEAD]);
    // Who it is, over the texts.
    face(c, row, left + 24.0, y + 11.0, 60.0);
    c.line(left + 100.0, y + 29.0, mid - 124.0, 26.0, 700, INK, &row.name, 0);
    c.line(left + 100.0, y + 58.0, mid - 124.0, 20.0, 600, mood(row), &row.status, 0);
    c.block(left, y + HEAD - 2.0, w - LIST - 1.5, 2.0, 0.0, RULE);
    let right = left + mid;
    c.block(right, y + HEAD, 1.5, h - HEAD, 0.0, RULE);
    answers(c, v, row, [right + 1.5, y, ASIDE, h]);
}

/// The colour of how somebody is.
fn mood(row: &ChatRow) -> u32 {
    if ["Blocked", "Mad at you", "In the hospital"].iter().any(|s| row.status == *s || row.status == tr(s)) { BAD } else { DEEP }
}

/// A round portrait, or the first letter of the name.
fn face(c: &mut Canvas, row: &ChatRow, x: f32, y: f32, side: f32) {
    let (x0, y0, n) = (c.px(x), c.px(y), c.px(side));
    if !row.photo.as_ref().is_some_and(|p| c.picture(p, x0, y0, x0 + n, y0 + n, n as f32 / 2.0)) {
        c.block(x, y, side, side, side / 2.0, GREEN);
        c.line(x + side / 2.0, y + side / 2.0, side, side * 0.48, 700, WHITE, &row.name.chars().take(1).collect::<String>(), 1);
    }
    // (With him now: a green dot.)
    if row.near {
        let (r, at) = ((side * 0.13).max(8.0), side * 0.86);
        c.circle((x + at) * c.u, (y + at) * c.u, (r + 3.0) * c.u, WHITE);
        c.circle((x + at) * c.u, (y + at) * c.u, r * c.u, GREEN);
    }
}

fn count(c: &mut Canvas, x: f32, y: f32, n: u32) {
    c.circle(x * c.u, y * c.u, 16.0 * c.u, 0xd02c2c);
    c.line(x, y, 30.0, 19.0, 700, WHITE, &if n > 9 { "9+".to_owned() } else { n.to_string() }, 1);
}

/// How far a list is moved so that its chosen part is in view.
fn moved(high: &[f32], at: usize, room: f32) -> f32 {
    let all: f32 = high.iter().sum();
    if all <= room || at >= high.len() {
        return 0.0;
    }
    let from: f32 = high[..at].iter().sum();
    let next = if at + 1 < high.len() { 40.0 } else { 0.0 };
    (from + high[at] + next - room).clamp(0.0, all - room).min(from)
}

/// Draws within `top` to `bottom` only.
fn within(c: &mut Canvas, top: f32, bottom: f32, f: impl FnOnce(&mut Canvas)) {
    let clip = (c.px(top), c.px(bottom));
    let clip = std::mem::replace(&mut c.clip, clip);
    f(c);
    c.clip = clip;
}

fn people(c: &mut Canvas, v: &Chat, [x, y, w, h]: Area) {
    sheet(c, [x, y, w, h], PALE);
    c.line(x + 26.0, y + HEAD / 2.0, w - 50.0, 32.0, 700, DEEP, &tr("Messages"), 0);
    c.block(x, y + HEAD - 2.0, w, 2.0, 0.0, RULE);
    let (top, bottom, tall) = (y + HEAD + 6.0, y + h - 8.0, 92.0);
    let room = bottom - top;
    let off = moved(&vec![tall; v.rows.len()], v.chosen, room);
    within(c, top, bottom, |c| {
        for (i, row) in v.rows.iter().enumerate() {
            let at = top - off + i as f32 * tall;
            if at + tall <= top || at >= bottom {
                continue;
            }
            // (The ring is where the keys are: here, or at the answers.)
            let on = i == v.chosen;
            let ring = on && !v.thread;
            let (edge, fill) = if ring { (ORANGE, TINT) } else if on { (GREEN, TINT) } else { (RULE, WHITE) };
            c.framed([x + 14.0, at + 4.0, w - 32.0, tall - 8.0], 8.0, if ring { 3.0 } else { 1.0 }, edge, fill);
            face(c, row, x + 26.0, at + 15.0, 62.0);
            let end = x + w - 32.0;
            let left = x + 104.0;
            c.line(left, at + 31.0, end - left, 24.0, 700, INK, &row.name, 0);
            let last = end - left - if row.unread > 0 { 46.0 } else { 0.0 };
            // (Cut where it is too long, never smaller.)
            let shrink = std::mem::replace(&mut c.shrink, 1.0);
            c.line(left, at + 62.0, last, 20.0, if row.unread > 0 { 700 } else { 400 }, if row.unread > 0 { INK } else { GREY }, &row.last, 0);
            c.shrink = shrink;
            if row.unread > 0 {
                count(c, end - 16.0, at + 60.0, row.unread);
            }
        }
        let all = v.rows.len() as f32 * tall;
        if all > room {
            c.block(x + w - 12.0, top + room * off / all, 6.0, room * room / all, 3.0, 0xb3bfca);
        }
    });
}

/// The chosen one, large, before the texts are opened.
fn card(c: &mut Canvas, row: &ChatRow, hint: &str, [x, y, w, _h]: Area) {
    let mid = x + w / 2.0;
    face(c, row, mid - 130.0, y + 96.0, 260.0);
    c.line(mid, y + 406.0, w - 80.0, 42.0, 700, INK, &row.name, 1);
    c.line(mid, y + 452.0, w - 80.0, 24.0, 600, mood(row), &row.status, 1);
    let at = y + 496.0;
    if !row.last.is_empty() {
        let wide = 620.0;
        let lines = c.wrap_px(&row.last, c.px(wide), SANS, SIZE);
        let n = lines.len().min(4);
        let font = c.font(SIZE, 400, SANS);
        let most = lines.iter().take(n).map(|l| c.measure(&font, l) as f32 / c.u).fold(0.0, f32::max);
        let (bw, bh) = (most + 48.0, n as f32 * STEP + 28.0);
        c.block(mid - bw / 2.0, at, bw, bh, 18.0, THEIRS);
        for (i, l) in lines.iter().take(n).enumerate() {
            // (Longer than this: the rest is in the thread.)
            let text = if i + 1 == n && lines.len() > n { format!("{l}...") } else { l.clone() };
            c.line(mid, at + 14.0 + (i as f32 + 0.5) * STEP, wide + 40.0, SIZE, 400, INK, &text, 1);
        }
        if row.unread > 0 {
            count(c, mid + bw / 2.0 - 4.0, at + 4.0, row.unread);
        }
    }
    let words = hint.split_whitespace().skip(1).collect::<Vec<_>>().join(" ");
    if !words.is_empty() {
        // (Told, not a choice of its own: A opens it.)
        let bw = (c.measure(&c.font(24.0, 700, SANS), &words) as f32 / c.u + 80.0).max(260.0);
        c.block(mid - bw / 2.0, y + 730.0, bw, 60.0, 8.0, DEEP);
        c.line(mid, y + 760.0, bw - 30.0, 24.0, 700, WHITE, &words, 1);
    }
}

/// The bubbles, the newest at the foot; the oldest go out at the top.
fn texts(c: &mut Canvas, bubbles: &[Bubble], [x, y, w, h]: Area) {
    let most = w - 170.0;
    within(c, y, y + h, |c| {
        let mut foot = y + h - 24.0;
        for (k, b) in bubbles.iter().enumerate().rev() {
            if foot < y {
                break;
            }
            if b.side == Side::Note {
                let lines = c.wrap_px(&b.text, c.px(w - 80.0), SANS, 20.0);
                foot -= lines.len() as f32 * 27.0 + 8.0;
                for (i, l) in lines.iter().enumerate() {
                    c.line(x + w / 2.0, foot + 13.0 + i as f32 * 27.0, w - 60.0, 20.0, 600, GREY, l, 1);
                }
                foot -= 14.0;
                continue;
            }
            let lines = c.wrap_px(&b.text, c.px(most), SANS, SIZE);
            let font = c.font(SIZE, 400, SANS);
            let widths: Vec<f32> = lines.iter().map(|l| c.measure(&font, l) as f32 / c.u).collect();
            // The sticker after the last word, or on a line of its own.
            let last = widths.last().copied().unwrap_or(0.0);
            let own = b.sticker.is_some() && last + STICKER + 8.0 > most;
            let rows = lines.len() as f32 + if own { 1.0 } else { 0.0 };
            let mut wide = widths.iter().copied().fold(0.0, f32::max);
            if b.sticker.is_some() && !own {
                wide = wide.max(last + STICKER + 8.0);
            }
            let (bw, bh) = ((wide + 40.0).max(60.0), rows * STEP + 22.0);
            foot -= bh;
            let mine = b.side == Side::Mine;
            let (fill, ink) = if mine { (DEEP, WHITE) } else { (THEIRS, INK) };
            let left = if mine { x + w - 30.0 - bw } else { x + 30.0 };
            c.block(left, foot, bw, bh, 18.0, fill);
            // (Only the last of a run has the sharp corner.)
            if bubbles.get(k + 1).is_none_or(|next| next.side != b.side) {
                c.block(if mine { left + bw - 22.0 } else { left }, foot + bh - 22.0, 22.0, 22.0, 4.0, fill);
            }
            for (i, l) in lines.iter().enumerate() {
                c.line(left + 20.0, foot + 11.0 + (i as f32 + 0.5) * STEP, most + 8.0, SIZE, 400, ink, l, 0);
            }
            if let Some(p) = b.sticker.and_then(network::picture) {
                let sx = left + 20.0 + if own { 0.0 } else { last + 8.0 };
                c.icon(p, sx, foot + 11.0 + (rows - 1.0) * STEP + 1.5, STICKER);
            }
            foot -= if k > 0 && bubbles[k - 1].side != b.side { 16.0 } else { 7.0 };
        }
    });
}

/// What he can answer, under each other (up and down go through them).
fn answers(c: &mut Canvas, v: &Chat, row: &ChatRow, [x, y, w, h]: Area) {
    let (top, bottom) = (y + HEAD, y + h - 10.0);
    c.block(x, top, w, h - HEAD - 9.0, 0.0, PALE);
    c.block(x, y + h - 30.0, w, 30.0, 9.0, PALE);
    if v.replies.is_empty() {
        // (Somebody who only writes, the Accountant, isn't blocked.)
        let blocked = row.status == tr("Blocked");
        let lines = if blocked { vec![tr("You blocked this contact."), tr("You can't text or call each other.")] } else { vec![tr("No replies needed.")] };
        let mut at = top + 30.0;
        for (i, l) in lines.iter().enumerate() {
            at = c.para(x + 26.0, at, w - 52.0, 22.0, if blocked && i == 0 { BAD } else { GREY }, l, 4) + 10.0;
        }
        return;
    }
    c.line(x + 26.0, y + HEAD / 2.0, w - 210.0, 26.0, 700, INK, &tr("Reply"), 0);
    c.line(x + w - 26.0, y + HEAD / 2.0, 150.0, 20.0, 600, GREY, &v.hints[0], 2);
    let top = top + 8.0;
    let wide = w - 52.0 - 44.0;
    let lines: Vec<Vec<String>> = v.replies.iter().map(|r| c.wrap_px(r, c.px(wide), SANS, 23.5)).collect();
    let high: Vec<f32> = lines.iter().map(|l| 46.0 + 30.0 * l.len().clamp(1, 4) as f32).collect();
    let room = bottom - top;
    let (off, all) = (moved(&high, v.reply, room), high.iter().sum::<f32>());
    within(c, top, bottom, |c| {
        let mut at = top - off;
        for (i, l) in lines.iter().enumerate() {
            let on = i == v.reply;
            let b = [x + 26.0, at + 9.0, w - 52.0, high[i] - 18.0];
            if on {
                c.block(b[0] - 7.0, b[1] - 7.0, b[2] + 14.0, b[3] + 14.0, 14.0, ORANGE);
                c.block(b[0] - 3.0, b[1] - 3.0, b[2] + 6.0, b[3] + 6.0, 11.0, WHITE);
            }
            c.framed(b, 8.0, 2.0, if on { DEEP } else { 0x9fb0bf }, if on { DEEP } else { WHITE });
            for (k, t) in l.iter().take(4).enumerate() {
                c.line(b[0] + 22.0, at + 23.0 + (k as f32 + 0.5) * 30.0, wide + 10.0, 23.0, 600, if on { WHITE } else { INK }, t, 0);
            }
            at += high[i];
        }
        if all > room {
            c.block(x + w - 12.0, top + room * off / all, 6.0, room * room / all, 3.0, 0xb3bfca);
        }
    });
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::super::super::*;
    use super::*;
    use std::path::PathBuf;

    /// With DESK_OUT=<folder> each page is written there as a PNG;
    /// DESK_FACE=<file>: a portrait.
    #[test]
    fn messages_are_drawn_on_the_computer() {
        let photo = std::env::var_os("DESK_FACE").map(PathBuf::from);
        let row = |n: &str, st: &str, last: &str, unread| ChatRow { name: n.into(), photo: photo.clone().filter(|_| n.len() % 2 == 1), status: st.into(), near: n == "Mandy", last: last.into(), unread };
        let books = "Morning. Your businesses made $92,350, it's in your bank. Vice Dock $12,400, The Rusty Anchor $9,800, Dynamix Fitness $8,000, The Vault $7,900, Riverbank Waterside Bar $7,400, Paradise Garage $6,900, Electric Boulevard $6,200, Empowered Electronics $5,900, 24/7 Bayside $5,300, Thorpe Adventures $4,600, Liquor Store NW 1st $4,400, PeeWee's Belville $4,250, Salon Belle $3,800, VC Network $3,000.";
        let rows = vec![
            row("Brian", "Has work for you", "got the plane gassed up. you got a boat?", 1), row("Mandy", "With you", "nobody shoots at my man but me", 0),
            row("Cal", "Available", "typing...", 0), row("Dunk", "Available", "yo", 0), row("Vicki", "Available", "kid is asleep. talk quiet", 12),
            row("DWNPLY", "Available", "new shoes drop friday. i got you a pair", 1), row("Juan Gomez", "Cartel contact", "113g of crystal is there. check your stash", 0),
            row("Lucia", "Blocked", "ill take care of ur car. keys are in the canal btw", 0), row("Raymond", "Selling at La Casita", "cash goes on the counter", 3), row("Accountant", "Keeps your books", books, 1),
        ];
        let b = |side, t: &str, sticker| Bubble { side, text: t.into(), sticker };
        use AppIcon::{EmEyes, EmKiss, EmLips};
        use Side::{Mine, Note, Theirs};
        let list = |chosen| Chat { rows: rows.clone(), chosen, hints: ["A  Open chat".into(), "B  Back".into()], ..Chat::default() };
        let thread = |chosen, bubbles: Vec<Bubble>, replies: &[&str], reply| Chat { rows: rows.clone(), chosen, thread: true, bubbles, replies: replies.iter().map(|r| r.to_string()).collect(), reply, hints: ["A  Send".into(), "B  Back".into()] };
        let mandy = vec![b(Mine, "You busy babe?", None), b(Theirs, "always busy missing you. dinner date or shootout date?", Some(EmKiss)), b(Mine, "Shootout. Bring the gun", None), b(Theirs, "ooh my favorite kind of date. omw babe", Some(EmEyes)), b(Note, "Mandy joined you", None), b(Theirs, "nobody shoots at my man but me", Some(EmLips)), b(Theirs, "...", None)];
        let mut juan: Vec<Bubble> = (0..9).flat_map(|_| [b(Theirs, "what you need", None), b(Mine, "Crystal", None), b(Theirs, "i got that. how much you want", None)]).collect();
        juan.push(b(Theirs, "THE NEWEST TEXT", None));
        let drugs = ["Weed", "Purple Dank", "Shrooms", "Pills", "Acid", "Molly", "Crystal", "Quarter pound, 113g of the good stuff: $8,158", "Pound, 453g: $30,985", "Kilo, 1,000g: $64,600", "Something else"];
        let pages = [
            ("chat-list", list(0)),
            ("chat-list-end", list(9)),
            ("chat-thread", thread(1, mandy, &["Wait here babe", "You're the best", "Head home babe"], 1)),
            ("chat-long", thread(6, juan, &drugs, 10)),
            ("chat-books", thread(9, vec![b(Theirs, "Morning. Thorpe Adventures made $4,600. It's in your bank.", None), b(Theirs, books, None)], &[], 0)),
            ("chat-blocked", thread(7, vec![b(Mine, "its over lucia. im breaking up with you", None), b(Theirs, "excuse me??", None), b(Note, "You blocked Lucia", None)], &[], 0)),
            ("chat-none", Chat::default()),
        ];
        for (name, chat) in pages {
            let desk = Desk { apps: vec![(AppIcon::Messages, "Messages".into())], open: Some(0), bank: "$1,204,500".into(), time: "10:40 AM".into(), day: "Tuesday".into(), wall: std::env::var_os("DESK_WALL").map(Into::into), ..Desk::default() };
            let px = draw(&Page { desk: Some(desk), chat: Some(chat), ..Page::default() }, 1920, 1080);
            assert_eq!(px.len(), 1920 * 1080, "{name}");
            if let Some(dir) = std::env::var_os("DESK_OUT") {
                std::fs::write(PathBuf::from(dir).join(format!("{name}.png")), super::super::super::super::png::encode(1920, 1080, &px, true)).unwrap();
            }
        }
    }

    #[test]
    fn the_chosen_one_is_always_in_view() {
        for n in 1..30 {
            for at in 0..n {
                let off = moved(&vec![92.0; n], at, 741.0);
                let y = at as f32 * 92.0 - off;
                assert!(y >= 0.0 && y + 92.0 <= 741.5, "{at} of {n}");
            }
        }
    }
}
