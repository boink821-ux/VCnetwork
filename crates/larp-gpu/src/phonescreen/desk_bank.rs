//! Bank on the computer's screen (desk.rs): the balance and what to do with
//! it on the left, the last payments on the right.
use super::super::{AppIcon, Bank, Canvas};
use super::{Area, GOOD, GREY, INK, ORANGE, PALE, RULE, WHITE, sheet, toast};
use larp_i18n::tr;

/// The bank's own navy, as on its logo (the owner's pick, 2026-12-31).
const NAVY: u32 = 0x10263f;
const HEAD: f32 = 84.0;
const SIDE: f32 = 640.0;
/// One payment's height.
const LINE: f32 = 74.0;

pub(super) fn paint(c: &mut Canvas, b: &Bank, area: Area) {
    let [x, y, w, h] = area;
    sheet(c, area, WHITE);
    c.app_icon(AppIcon::Bank, x + 24.0, y + 15.0, 54.0);
    c.line(x + 94.0, y + 30.0, w - 130.0, 32.0, 700, NAVY, &tr("Bank of Hialeah"), 0);
    c.line(x + 94.0, y + 61.0, w - 130.0, 19.0, 600, GREY, &tr("Mattress not included"), 0);
    let top = y + HEAD;
    c.block(x, top, SIDE, h - HEAD, 9.0, PALE);
    c.block(x, top, SIDE, 30.0, 0.0, PALE);
    c.block(x + SIDE - 20.0, top, 20.0, h - HEAD, 0.0, PALE);
    c.block(x, top - 2.0, w, 2.0, 0.0, RULE);
    c.block(x + SIDE, top, 1.5, h - HEAD, 0.0, RULE);

    // What he has: here, and in BuckMe.
    let (lx, lw) = (x + 28.0, SIDE - 56.0);
    let cy = top + 26.0;
    c.block(lx, cy, lw, 226.0, 12.0, NAVY);
    c.line(lx + 28.0, cy + 38.0, lw - 56.0, 21.0, 600, 0xd3dcea, &tr("Your balance"), 0);
    c.line(lx + 28.0, cy + 94.0, lw - 56.0, 58.0, 700, WHITE, &b.balance, 0);
    c.block(lx + 28.0, cy + 154.0, lw - 56.0, 1.5, 0.0, 0x47617f);
    c.line(lx + 28.0, cy + 190.0, 250.0, 21.0, 600, 0xd3dcea, &tr("In BuckMe"), 0);
    c.line(lx + lw - 28.0, cy + 190.0, 270.0, 26.0, 700, WHITE, &b.cash, 2);

    for (i, (name, amount)) in b.acts.iter().enumerate() {
        act(c, [lx, cy + 262.0 + i as f32 * 92.0, lw, 72.0], name, amount, i == b.chosen, b.off[i]);
    }
    c.line(lx, cy + 262.0 + 3.0 * 92.0 + 12.0, lw, 20.0, 600, GREY, &b.hints[0], 0);

    // The last payments, as many as there is room for.
    let (rx, rw) = (x + SIDE + 36.0, w - SIDE - 72.0);
    c.line(rx, top + 44.0, rw, 26.0, 700, INK, &tr("Latest"), 0);
    let from = top + 74.0;
    c.block(rx, from, rw, 2.0, 0.0, INK);
    if b.log.is_empty() {
        c.line(rx, from + 44.0, rw, 24.0, 700, INK, &tr("Nothing yet."), 0);
        c.para(rx, from + 66.0, rw, 21.0, GREY, &tr("Rent, takings and sales land here."), 2);
    }
    let fit = ((y + h - 12.0 - from) / LINE) as usize;
    for (i, (what, when, amount, came)) in b.log.iter().take(fit).enumerate() {
        let ly = from + 2.0 + i as f32 * LINE;
        c.line(rx, ly + 25.0, rw - 270.0, 23.0, 600, INK, what, 0);
        c.line(rx, ly + 52.0, rw - 270.0, 19.0, 400, GREY, when, 0);
        c.line(rx + rw, ly + 37.0, 250.0, 25.0, 700, if *came { GOOD } else { INK }, amount, 2);
        c.block(rx, ly + LINE - 1.5, rw, 1.5, 0.0, RULE);
    }
    if let Some(line) = &b.notice {
        toast(c, line, false, x + w / 2.0, y + h - 110.0);
    }
}

/// One thing to do and its amount; grey while it can't be done.
fn act(c: &mut Canvas, at: Area, name: &str, amount: &str, on: bool, off: bool) {
    if !off {
        return c.push(at, name, Some(amount), on, NAVY);
    }
    let [x, y, w, h] = at;
    if on {
        c.block(x - 7.0, y - 7.0, w + 14.0, h + 14.0, 14.0, ORANGE);
        c.block(x - 3.0, y - 3.0, w + 6.0, h + 6.0, 11.0, WHITE);
    }
    c.framed(at, 8.0, 2.0, 0xc6d0d9, 0xe4e9ee);
    c.line(x + 22.0, y + h / 2.0, w * 0.55 - 30.0, 24.0, 600, GREY, name, 0);
    c.line(x + w - 22.0, y + h / 2.0, w * 0.45, 25.0, 600, GREY, amount, 2);
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::super::super::{Page, draw};
    use super::super::Desk;
    use super::*;

    #[test]
    fn the_bank_is_drawn_on_the_computer() {
        let log: Vec<(String, String, String, bool)> = [("Star Point rent", "Today", "+$4,000", true), ("To BuckMe", "Today", "-$25,000", false), ("Pole position", "Yesterday", "+$12,480", true), ("Banshee", "2 days ago", "-$165,000", false)]
            .map(|l| (l.0.into(), l.1.into(), l.2.into(), l.3)).to_vec();
        let long = log.iter().cycle().take(20).cloned().collect();
        let of = |balance: &str, chosen, off, log, notice: Option<&str>| Bank {
            balance: balance.into(), cash: "$8,310".into(), chosen, off, log, notice: notice.map(Into::into),
            acts: [("Move all to BuckMe".into(), balance.into()), ("Move some".into(), "\u{25c4}  $1,000,000  \u{25ba}".into()), ("Deposit".into(), "\u{25c4}  $1,000,000  \u{25ba}".into())],
            hints: ["A  Move the money".into(), "B  Back".into()],
        };
        let all = [
            ("bank-some", of("$1,204,500", 1, [false; 3], log, None)),
            ("bank-empty", of("$0", 0, [true, true, false], vec![], None)),
            ("bank-long", of("$1,204,500", 2, [false; 3], long, Some("Depositing $8,310..."))),
        ];
        for (name, bank) in all {
            let desk = Desk { apps: vec![(AppIcon::Bank, "Bank".into())], open: Some(0), bank: bank.balance.clone(), time: "10:40 AM".into(), day: "Tuesday".into(), wall: std::env::var_os("DESK_WALL").map(Into::into), ..Desk::default() };
            let px = draw(&Page { desk: Some(desk), bank: Some(bank), ..Page::default() }, 1920, 1080);
            // The balance's own navy.
            assert_eq!(px[190 * 1920 + 700], [0x10, 0x26, 0x3f, 255], "{name}");
            if let Some(dir) = std::env::var_os("DESK_OUT") {
                std::fs::write(std::path::PathBuf::from(dir).join(format!("{name}.png")), super::super::super::super::png::encode(1920, 1080, &px, true)).unwrap();
            }
        }
    }
}
