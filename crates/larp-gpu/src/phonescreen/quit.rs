//! "Done for tonight?": the page of the network's Save and quit bar (the
//! owner's pick of three looks, 2026-12-24).
use super::{Canvas, network};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Quit {
    pub title: String,
    pub about: String,
    /// None while it saves.
    pub acts: Vec<String>,
    pub chosen: usize,
    pub hints: [String; 2],
}

const NIGHT: u32 = 0x0c0f14;
const PANEL: u32 = 0x181e26;
const WHITE: u32 = 0xf2f5f7;
const SOFT: u32 = 0xa7b1ba;

pub(super) fn paint(c: &mut Canvas, q: &Quit) {
    c.block(0., 0., 320., 640., 0., NIGHT);
    if let Some(p) = network::picture(network::AppIcon::Quit) {
        // (As large as its picture is: smooth edges.)
        c.icon(p, 106.25, 74., 107.5);
    }
    c.print(160., 194., 300., 24., 700, WHITE, &q.title, 1);
    c.print(160., 231., 296., 14., 600, SOFT, &q.about, 1);
    for (i, line) in q.acts.iter().enumerate() {
        let y = 300. + i as f32 * 60.;
        if i == q.chosen { sunset(c, 16., y, 288., 50., 14.) } else { c.block(16., y, 288., 50., 14., PANEL) }
        c.print(160., y + 14., 270., 16.5, 700, WHITE, line, 1);
    }
    c.print(18., 600., 130., 13., 600, SOFT, &q.hints[0], 0);
    c.print(302., 600., 130., 13., 600, SOFT, &q.hints[1], 2);
}

/// A round block from pink to orange.
fn sunset(c: &mut Canvas, x: f32, y: f32, w: f32, h: f32, r: f32) {
    const FROM: [f32; 3] = [255., 47., 135.];
    const TO: [f32; 3] = [255., 138., 74.];
    let u = c.u;
    let (x, y, w, h, r) = (x * u, y * u, w * u, h * u, r * u);
    for py in y as i32 - 1..=(y + h) as i32 + 1 {
        for px in x as i32 - 1..=(x + w) as i32 + 1 {
            let (fx, fy) = (px as f32 + 0.5, py as f32 + 0.5);
            let (dx, dy) = ((fx - x - w / 2.).abs() - w / 2. + r, (fy - y - h / 2.).abs() - h / 2. + r);
            let out = dx.max(0.).hypot(dy.max(0.)) + dx.max(dy).min(0.) - r;
            let t = ((fx - x) / w).clamp(0., 1.);
            let rgb = (0..3).fold(0, |all, i| all << 8 | (FROM[i] + (TO[i] - FROM[i]) * t) as u32);
            c.blend(px, py, rgb, 0.5 - out);
        }
    }
}
