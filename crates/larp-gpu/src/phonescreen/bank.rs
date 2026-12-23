//! The bank's page: the balance on a sunset card, what to do with it, and
//! the last payments. Logical phone units (320 wide), as network.rs.
use super::network::{self, AppIcon, PINK};
use super::Canvas;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Bank {
    pub balance: String,
    pub cash: String,
    /// What can be done: a name and an amount; the last two's amount turns.
    pub acts: [(String, String); 3],
    pub chosen: usize,
    pub off: [bool; 3],
    /// The last payments: from what, when, how much, and whether it came in.
    pub log: Vec<(String, String, String, bool)>,
    pub hints: [String; 2],
    pub notice: Option<String>,
}

const NIGHT: u32 = 0x0c0f14;
const PANEL: u32 = 0x181e26;
const WHITE: u32 = 0xf2f5f7;
const SOFT: u32 = 0xa7b1ba;
const MINT: u32 = 0x6fe0a8;
pub const LINES: usize = 4;

fn sunset(k: f32) -> u32 {
    let mix = |a: u32, b: u32, k: f32| (0..3).fold(0, |all, i| {
        let c = |v: u32| (v >> (16 - 8 * i) & 0xff) as f32;
        all << 8 | (c(a) + (c(b) - c(a)) * k).round() as u32
    });
    if k < 0.55 { mix(0x0b6f78, 0xd1387f, k / 0.55) } else { mix(0xd1387f, 0xf08a4a, (k - 0.55) / 0.45) }
}

pub(super) fn paint(c: &mut Canvas, b: &Bank) {
    c.block(0., 0., 320., 640., 0., NIGHT);
    if let Some(p) = network::picture(AppIcon::Bank) {
        c.icon(p, 16., 26., 38.);
    }
    c.print(62., 27., 180., 20., 700, WHITE, "Bank of Hialeah", 0);
    c.print(62., 50., 200., 12., 600, SOFT, "Mattress not included", 0);
    // The card: across the sunset, its corners round.
    let (x0, y0, x1, y1) = (c.px(16.), c.px(80.), c.px(304.), c.px(190.));
    let r = 15. * c.u;
    for y in y0..y1 {
        for x in x0..x1 {
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            let dx = (x0 as f32 + r - fx).max(fx - (x1 as f32 - r)).max(0.);
            let dy = (y0 as f32 + r - fy).max(fy - (y1 as f32 - r)).max(0.);
            let k = ((fx - x0 as f32) / (x1 - x0) as f32 * 0.72 + (fy - y0 as f32) / (y1 - y0) as f32 * 0.28).clamp(0., 1.);
            c.blend(x, y, sunset(k), (r - (dx * dx + dy * dy).sqrt() + 0.5).clamp(0., 1.));
        }
    }
    c.print(32., 94., 200., 13., 600, WHITE, "Your balance", 0);
    c.print(32., 112., 256., 34., 700, WHITE, &b.balance, 0);
    c.print(32., 161., 100., 12.5, 600, WHITE, "In BuckMe", 0);
    c.print(288., 160., 150., 14., 700, WHITE, &b.cash, 2);
    for (i, (name, amount)) in b.acts.iter().enumerate() {
        let y = 202. + i as f32 * 48.;
        if i == b.chosen {
            c.block(16., y, 288., 43., 12., PINK);
            c.block(18.4, y + 2.4, 283.2, 38.2, 10., PANEL);
        } else {
            c.block(16., y, 288., 43., 12., PANEL);
        }
        let ink = if b.off[i] { SOFT } else { WHITE };
        c.print(30., y + 12.5, 145., 15., 600, ink, name, 0);
        c.print(290., y + 11.5, 122., 16., 700, if b.off[i] { SOFT } else { MINT }, amount, 2);
    }
    c.print(18., 352., 200., 13., 700, SOFT, "Latest", 0);
    if b.log.is_empty() {
        c.print(18., 378., 284., 14.5, 600, WHITE, "Nothing yet.", 0);
        c.print(18., 400., 284., 13., 400, SOFT, "Rent, takings and sales land here.", 0);
    }
    for (i, (what, when, amount, came)) in b.log.iter().take(LINES).enumerate() {
        let y = 372. + i as f32 * 44.;
        c.block(18., y + 42., 284., 1., 0., 0x232b35);
        c.print(18., y + 4., 175., 14.5, 600, WHITE, what, 0);
        c.print(18., y + 23., 175., 11.5, 400, SOFT, when, 0);
        c.print(302., y + 11., 110., 15., 700, if *came { MINT } else { WHITE }, amount, 2);
    }
    c.print(18., 600., 140., 13., 600, SOFT, &b.hints[0], 0);
    c.print(302., 600., 130., 13., 600, SOFT, &b.hints[1], 2);
    if let Some(line) = &b.notice {
        c.block(14., 554., 292., 36., 10., PINK);
        c.print(160., 562., 272., 14.5, 700, NIGHT, line, 1);
    }
}
