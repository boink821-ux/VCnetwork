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

struct Paint {
    w: i32,
    h: i32,
    /// Premultiplied: red, green, blue, alpha, 0-1.
    px: Vec<[f32; 4]>,
}

impl Paint {
    fn over(&mut self, x: i32, y: i32, rgb: u32, a: f32) {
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
    fn boxed(&mut self, b: [f32; 4], r: f32, rgb: u32, a: f32, line: Option<f32>) {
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

    /// Words with their middle at `y`, from `x` on.
    fn words(&mut self, font: &Font, x: i32, y: i32, tall: i32, text: &str, rgb: u32, a: f32) {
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
fn packed(p: &Paint) -> Vec<u32> {
    p.px.iter().map(|c| {
        let [r, g, b, a] = c.map(|v| (v * 255.0).round().clamp(0.0, 255.0) as u32);
        a << 24 | r.min(a) << 16 | g.min(a) << 8 | b.min(a)
    }).collect()
}

const WHITE: u32 = 0xffffff;
const INK: u32 = 0x0c0e12;

/// The line for a screen `screen` pixels high: width, height, and
/// premultiplied pixels (alpha in the top byte, then red, green, blue).
pub fn pill(line: &str, screen: i32) -> (i32, i32, Vec<u32>) {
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
    let lead = if button { n(12.0) + disc + gap + disc + n(14.0) } else { n(24.0) };
    let w = lead + wide + n(26.0);
    let mut p = Paint { w, h, px: vec![[0.0; 4]; (w * h) as usize] };
    p.boxed([0.0, 0.0, w as f32, h as f32], h as f32 / 2.0, INK, 0.66, None);
    let mid = h / 2;
    if button {
        let top = (h - disc) as f32 / 2.0;
        let d = disc as f32;
        // The pad's button, with the ring of the game's holds.
        let x = n(12.0) as f32;
        p.boxed([x + 3.0 * k, top + 3.0 * k, x + d - 3.0 * k, top + d - 3.0 * k], d / 2.0 - 3.0 * k, WHITE, 1.0, None);
        if hold {
            p.boxed([x, top, x + d, top + d], d / 2.0, WHITE, 0.55, Some(1.6 * k));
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

const ALARM: u32 = 0xe5302a;
const SAND: u32 = 0xffd23f;

/// An emergency alert at the top of the screen: a warning sign on red, a
/// heading and a line. Size and pixels as [`pill`]'s.
pub fn alert(title: &str, line: &str, screen: i32) -> (i32, i32, Vec<u32>) {
    let k = (screen as f32 / 1080.0).clamp(0.6, 3.0);
    let n = |v: f32| (v * k).round() as i32;
    let title = title.to_uppercase();
    let (head, body) = (Font::new(n(32.0), 700, "Bahnschrift SemiCondensed"), Font::new(n(22.0), 600, "Bahnschrift SemiCondensed"));
    let probe = Surface::new(4, 4);
    let wide = probe.measure(&head, &title).max(probe.measure(&body, line));
    let (h, side) = (n(96.0), n(96.0));
    let w = side + n(22.0) + wide + n(32.0);
    let mut p = Paint { w, h, px: vec![[0.0; 4]; (w * h) as usize] };
    let r = 14.0 * k;
    p.boxed([0.0, 0.0, w as f32, h as f32], r, INK, 0.82, None);
    // The red end: a rounded box, squared off on the inside.
    p.boxed([0.0, 0.0, side as f32, h as f32], r, ALARM, 1.0, None);
    p.boxed([side as f32 / 2.0, 0.0, side as f32, h as f32], 0.0, ALARM, 1.0, None);
    // The sign: a triangle with soft corners and a mark in it.
    let (cx, top, tall, half) = (side as f32 / 2.0, 20.0 * k, 54.0 * k, 32.0 * k);
    for y in 0..h {
        for x in 0..side {
            let (fx, fy) = ((x as f32 + 0.5 - cx).abs(), y as f32 + 0.5 - top);
            let slope = half.hypot(tall);
            let edge = ((fx * tall - fy * half) / slope).max(fy - tall) + 5.0 * k;
            let d = if edge > 0.0 { edge - 5.0 * k } else { -5.0 * k };
            p.over(x, y, SAND, (0.5 - d).clamp(0.0, 1.0));
        }
    }
    p.boxed([cx - 3.4 * k, top + 19.0 * k, cx + 3.4 * k, top + 37.0 * k], 3.0 * k, INK, 1.0, None);
    p.boxed([cx - 3.6 * k, top + 40.5 * k, cx + 3.6 * k, top + 47.7 * k], 3.6 * k, INK, 1.0, None);
    p.words(&head, side + n(22.0), n(34.0), n(32.0) * 6 / 5, &title, WHITE, 1.0);
    p.words(&body, side + n(22.0), n(67.0), n(22.0) * 6 / 5, line, 0xffd9d2, 1.0);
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
        let (w, h, px) = pill(line, screen);
        assert_eq!(px.len(), (w * h) as usize);
        assert_eq!(px[0], 0);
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
fn an_alert_is_red_and_has_its_words() {
    for screen in [1080, 2160] {
        let (w, h, px) = alert("Hurricane warning", "Evacuation order for Vice City. Landfall in about 5 minutes.", screen);
        assert_eq!((px.len(), px[0]), ((w * h) as usize, 0));
        assert!(px[(h / 2 * w + 4) as usize] == 0xff00_0000 | ALARM);
        assert!(w < screen * 16 / 9 / 2);
        if let Ok(dir) = std::env::var("PILL_PREVIEW") {
            let raw: Vec<u8> = px.iter().flat_map(|p| p.to_le_bytes()).collect();
            std::fs::write(format!("{dir}/alert-{w}x{h}.bgra"), raw).unwrap();
        }
    }
}
