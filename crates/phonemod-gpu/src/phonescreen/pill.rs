//! One line over the game, after its own button prompts: a soft dark pill,
//! the button in a ring (and the key a keyboard has for it), and what it
//! does in light capitals.

use super::text::{Font, Surface};

/// The parts of a line: whether it is held, and the words.
/// "Hold Y   Board" -> (true, true, "Board"); "Y   VC Network" -> (true,
/// false, "VC Network"); a notice has no button.
fn parts(line: &str) -> (bool, bool, &str) {
    let line = line.trim();
    for (start, hold) in [("Hold Y ", true), ("Y ", false)] {
        if let Some(rest) = line.strip_prefix(start) {
            return (true, hold, rest.trim());
        }
    }
    (false, false, line)
}

pub(super) struct Paint {
    pub(super) w: i32,
    pub(super) h: i32,
    /// Premultiplied: red, green, blue, alpha, 0-1.
    pub(super) px: Vec<[f32; 4]>,
}

impl Paint {
    pub(super) fn over(&mut self, x: i32, y: i32, rgb: u32, a: f32) {
        if a <= 0.0 || x < 0 || y < 0 || x >= self.w || y >= self.h {
            return;
        }
        let a = a.min(1.0);
        let p = &mut self.px[(y * self.w + x) as usize];
        let c = [(rgb >> 16) & 255, (rgb >> 8) & 255, rgb & 255].map(|v| v as f32 / 255.0);
        for (to, c) in p.iter_mut().zip([c[0], c[1], c[2], 1.0]) {
            *to = *to * (1.0 - a) + c * a;
        }
    }

    /// A rounded box; `line` wide edges only, if given.
    pub(super) fn boxed(&mut self, b: [f32; 4], r: f32, rgb: u32, a: f32, line: Option<f32>) {
        let (cx, cy) = ((b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0);
        let (hw, hh) = ((b[2] - b[0]) / 2.0 - r, (b[3] - b[1]) / 2.0 - r);
        for y in b[1].floor() as i32..=b[3].ceil() as i32 {
            for x in b[0].floor() as i32..=b[2].ceil() as i32 {
                let (dx, dy) = ((x as f32 + 0.5 - cx).abs() - hw, (y as f32 + 0.5 - cy).abs() - hh);
                let d = dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - r;
                let mut cover = (0.5 - d).clamp(0.0, 1.0);
                if let Some(t) = line {
                    cover = cover.min((0.5 + d + t).clamp(0.0, 1.0));
                }
                self.over(x, y, rgb, cover * a);
            }
        }
    }

    /// A ring round `m`, as much of it as `part` says, from the top to the right.
    fn ring(&mut self, m: [f32; 2], r: f32, thick: f32, rgb: u32, a: f32, part: f32) {
        if part <= 0.0 {
            return;
        }
        for y in (m[1] - r).floor() as i32..=(m[1] + r).ceil() as i32 {
            for x in (m[0] - r).floor() as i32..=(m[0] + r).ceil() as i32 {
                let (dx, dy) = (x as f32 + 0.5 - m[0], y as f32 + 0.5 - m[1]);
                let d = dx.hypot(dy);
                let cover = (r - d + 0.5).clamp(0.0, 1.0).min((d - (r - thick) + 0.5).clamp(0.0, 1.0));
                let round = dx.atan2(-dy).rem_euclid(std::f32::consts::TAU) / std::f32::consts::TAU;
                if round <= part {
                    self.over(x, y, rgb, cover * a);
                }
            }
        }
    }

    /// Words with their middle at `y`, from `x` on.
    pub(super) fn words(&mut self, font: &Font, x: i32, y: i32, tall: i32, text: &str, rgb: u32, a: f32) {
        let mut s = Surface::new(self.w, self.h);
        s.text(font, x, y - tall / 2, 0xffffff, text, [0, 0, self.w, self.h]);
        s.flush();
        let cover: Vec<u8> = s.bytes().chunks_exact(4).map(|p| p[1]).collect();
        for (i, c) in cover.into_iter().enumerate() {
            self.over(i as i32 % self.w, i as i32 / self.w, rgb, f32::from(c) / 255.0 * a);
        }
    }
}

/// Premultiplied bytes: alpha on top, then red, green, blue.
pub(super) fn packed(p: &Paint) -> Vec<u32> {
    p.px.iter().map(|c| {
        let [r, g, b, a] = c.map(|v| (v * 255.0).round().clamp(0.0, 255.0) as u32);
        a << 24 | r.min(a) << 16 | g.min(a) << 8 | b.min(a)
    }).collect()
}

const WHITE: u32 = 0xffffff;
const HOLD: &str = "HOLD";
const INK: u32 = 0x0c0e12;

/// The line for a screen `screen` pixels high: width, height, and
/// premultiplied pixels (alpha in the top byte, then red, green, blue).
/// `held`: how far Y is held at it, 0 to 1: its ring fills, as the game's does.
pub fn pill(line: &str, screen: i32, held: f32) -> (i32, i32, Vec<u32>) {
    let k = (screen as f32 / 1080.0).clamp(0.6, 3.0);
    let n = |v: f32| (v * k).round() as i32;
    let (button, hold, words) = parts(line);
    let words = if button { words.to_uppercase() } else { words.to_owned() };
    let face = "Bahnschrift SemiCondensed";
    let (big, small) = (Font::new(n(23.0), 600, face), Font::new(n(18.0), 700, face));
    let probe = Surface::new(4, 4);
    let (wide, y_wide, f_wide) = (probe.measure(&big, &words), probe.measure(&small, "Y"), probe.measure(&small, "F"));
    let h = n(50.0);
    let (disc, gap) = (n(32.0), n(8.0));
    // "HOLD" in words before the button: by the ring alone one just taps (the
    // owner, 2027-01-01).
    let before = if hold { n(20.0) + probe.measure(&big, HOLD) + n(10.0) } else { n(12.0) };
    let lead = if button { before + disc + gap + disc + n(14.0) } else { n(24.0) };
    let w = lead + wide + n(26.0);
    let mut p = Paint { w, h, px: vec![[0.0; 4]; (w * h) as usize] };
    p.boxed([0.0, 0.0, w as f32, h as f32], h as f32 / 2.0, INK, 0.66, None);
    let mid = h / 2;
    if button {
        let top = (h - disc) as f32 / 2.0;
        let d = disc as f32;
        // The pad's button, with the ring of the game's holds.
        if hold {
            p.words(&big, n(20.0), mid, n(23.0) * 6 / 5, HOLD, WHITE, 0.96);
        }
        let x = before as f32;
        let inside = if hold { 6.0 } else { 3.0 } * k;
        p.boxed([x + inside, top + inside, x + d - inside, top + d - inside], d / 2.0 - inside, WHITE, 1.0, None);
        if hold {
            let (middle, r) = ([x + d / 2.0, top + d / 2.0], d / 2.0 + 1.0 * k);
            p.ring(middle, r, 4.0 * k, WHITE, 0.35, 1.0);
            p.ring(middle, r, 4.0 * k, WHITE, 1.0, held);
        }
        p.words(&small, x as i32 + (disc - y_wide) / 2, mid, n(18.0) * 6 / 5, "Y", INK, 1.0);
        // The key.
        let x = x + d + gap as f32;
        p.boxed([x + 2.0 * k, top + 3.0 * k, x + d - 2.0 * k, top + d - 3.0 * k], 6.0 * k, WHITE, 0.9, Some(1.8 * k));
        p.words(&small, x as i32 + (disc - f_wide) / 2, mid, n(18.0) * 6 / 5, "F", WHITE, 1.0);
    }
    p.words(&big, lead, mid, n(23.0) * 6 / 5, &words, WHITE, 0.96);
    (w, h, packed(&p))
}

/// The card of a phone's emergency alert: light, with dark words and a blue OK.
const CARD: u32 = 0xf2f3f5;
const DARK: u32 = 0x1b1d21;
const BLUE: u32 = 0x2f62d9;

/// `text` in lines no wider than `most`.
fn wrap(probe: &Surface, font: &Font, text: &str, most: i32) -> Vec<String> {
    let mut all: Vec<String> = Vec::new();
    for word in text.split_whitespace() {
        match all.last_mut().map(|l| (format!("{l} {word}"), l)) {
            Some((longer, l)) if probe.measure(font, &longer) <= most => *l = longer,
            _ => all.push(word.to_owned()),
        }
    }
    all
}

/// An emergency alert as a phone shows it: heading, words, and under them (after
/// a line break in `line`) the time. Size and pixels as [`pill`]'s.
pub fn alert(title: &str, line: &str, screen: i32) -> (i32, i32, Vec<u32>) {
    let k = (screen as f32 / 1080.0).clamp(0.6, 3.0);
    let n = |v: f32| (v * k).round() as i32;
    let face = "Segoe UI";
    let (head, body) = (Font::new(n(25.0), 600, face), Font::new(n(19.0), 400, face));
    let ok = Font::new(n(19.0), 600, face);
    let probe = Surface::new(4, 4);
    let (w, side, step) = (n(370.0), n(24.0), n(26.0));
    let (words, time) = line.split_once('\n').unwrap_or((line, ""));
    let lines = wrap(&probe, &body, words, w - 2 * side);
    let top = n(82.0);
    let end = top + lines.len() as i32 * step;
    let h = end + n(86.0);
    let mut p = Paint { w, h, px: vec![[0.0; 4]; (w * h) as usize] };
    p.boxed([0.0, 0.0, w as f32, h as f32], 22.0 * k, CARD, 0.96, None);
    p.words(&head, side, n(40.0), n(25.0) * 6 / 5, title, DARK, 1.0);
    for (i, l) in lines.iter().enumerate() {
        p.words(&body, side, top + i as i32 * step, n(19.0) * 6 / 5, l, DARK, 1.0);
    }
    p.words(&body, side, end + n(8.0), n(19.0) * 6 / 5, time, DARK, 0.75);
    p.words(&ok, (w - probe.measure(&ok, "OK")) / 2, h - n(32.0), n(19.0) * 6 / 5, "OK", BLUE, 1.0);
    (w, h, packed(&p))
}

#[test]
fn a_line_is_a_button_and_words() {
    assert_eq!(parts("Hold Y   Board"), (true, true, "Board"));
    assert_eq!(parts("Y   VC Network"), (true, false, "VC Network"));
    assert_eq!(parts("You got paid."), (false, false, "You got paid."));
}

#[test]
fn a_line_has_clear_corners_and_a_soft_ground() {
    for (i, (line, screen)) in [("Hold Y   Sell 40 pills for $10,901", 1080), ("Y   VC Network", 1080), ("Your boat is ready. Go to the marker.", 1080), ("Hold Y   Board", 2160)].into_iter().enumerate() {
        let (w, h, px) = pill(line, screen, 0.6);
        assert_eq!(px.len(), (w * h) as usize);
        assert_eq!(px[0], 0);
        // A hold says so in words, so it is wider than the same as a press.
        if let Some(rest) = line.strip_prefix("Hold ") {
            assert!(w > pill(rest, screen, 0.0).0 + 20);
        }
        let ground = px[(2 * w + w / 2) as usize] >> 24;
        assert!((150..190).contains(&ground), "{ground}");
        assert!(px.iter().all(|p| (0..3).all(|s| p >> (8 * s) & 255 <= p >> 24)));
        if let Ok(dir) = std::env::var("PILL_PREVIEW") {
            let raw: Vec<u8> = px.iter().flat_map(|p| p.to_le_bytes()).collect();
            std::fs::write(format!("{dir}/pill{i}-{w}x{h}.bgra"), raw).unwrap();
        }
    }
}

#[test]
fn the_ring_fills_as_y_is_held() {
    let light = |held: f32| -> u64 { pill("Hold Y   Take the backpack", 1080, held).2.iter().map(|p| u64::from(p & 255)).sum() };
    let all: Vec<u64> = [0.0, 0.25, 0.5, 0.75, 1.0].into_iter().map(light).collect();
    assert!(all.windows(2).all(|w| w[1] > w[0] + 2_000), "{all:?}");
}

#[test]
fn an_alert_is_a_card_with_all_its_words() {
    let words = "Leonida Weather Service: A STORM SURGE WARNING is in effect for this area for the danger of life-threatening flooding. A hurricane is close. Urgently complete efforts to protect life and property. Follow evacuation orders if given for this area to avoid drowning or being cut off from emergency services.";
    let (probe, font) = (Surface::new(4, 4), Font::new(19, 400, "Segoe UI"));
    let lines = wrap(&probe, &font, words, 322);
    assert_eq!(lines.join(" "), words);
    assert!(lines.iter().all(|l| probe.measure(&font, l) <= 322));
    for screen in [1080, 2160] {
        let (w, h, px) = alert("Extreme alert", &format!("{words}\nAug 20, 5:04 PM"), screen);
        assert_eq!((px.len(), px[0]), ((w * h) as usize, 0));
        assert!(px[(h / 2 * w + 4) as usize] >> 24 > 230);
        // A phone's card at the side, no sign across the screen.
        assert!(w < screen * 16 / 9 / 4 && h < screen / 2, "{w} {h}");
        if let Ok(dir) = std::env::var("PILL_PREVIEW") {
            let raw: Vec<u8> = px.iter().flat_map(|p| p.to_le_bytes()).collect();
            std::fs::write(format!("{dir}/alert-{w}x{h}.bgra"), raw).unwrap();
        }
    }
}
