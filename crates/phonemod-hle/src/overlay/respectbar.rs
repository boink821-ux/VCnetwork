//! His respect under the game's own bars at the top left (the owner,
//! 2027-01-01: "it will go under the purple bar on the top left"). As with the
//! bank's line (bankline.rs) the game has no script call that says when its bars
//! show or how many: a small piece of the screen's top left is looked at a few
//! times a second, in this thread of our own. Ours stands under the last of
//! them just as long as they are there; after a change of his respect it shows
//! for a while without them too, where it would stand under all three.

use larp_gpu::phonescreen::RESPECT_NEXT as NEXT;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// The rank's number, and how much he has in percent.
type Shows = (usize, u32);
/// (And till when it shows by itself.)
static NOW: Mutex<Option<(Shows, Option<Instant>, Instant)>> = Mutex::new(None);
/// Without news for so long there is no player (or the game loads).
const STALE: Duration = Duration::from_secs(3);
/// It shows by itself for so long after a change.
const ALONE_FOR: Duration = Duration::from_secs(7);

/// What there is to show, told again and again while he plays; see `STALE`.
pub fn set(rank: usize, percent: u32) {
    let mut now = NOW.lock().unwrap_or_else(|e| e.into_inner());
    let was = now.filter(|n| n.2.elapsed() < STALE);
    let alone = match was {
        Some((w, _, _)) if w != (rank, percent) => Some(Instant::now() + ALONE_FOR),
        Some((_, till, _)) => till,
        // (A save that was just loaded: no news.)
        None => None,
    };
    *now = Some(((rank, percent), alone, Instant::now()));
    drop(now);
    #[cfg(windows)]
    shown::start();
}

#[cfg_attr(not(windows), allow(dead_code))]
fn showing() -> Option<(Shows, bool)> {
    NOW.lock().unwrap_or_else(|e| e.into_inner()).filter(|n| n.2.elapsed() < STALE).map(|n| (n.0, n.1.is_some_and(|t| Instant::now() < t)))
}

/// The piece that is looked at, and where the first of the game's circles
/// stands in it, all from the screen's corner at 1080p.
#[cfg_attr(not(windows), allow(dead_code))]
const PIECE: (f32, f32) = (100.0, 190.0);
#[cfg_attr(not(windows), allow(dead_code))]
const FIRST: (f32, f32) = (45.0, 36.0);

/// A piece of the screen: 0x00RRGGBB, from the top.
#[cfg_attr(not(windows), allow(dead_code))]
struct Piece<'a> {
    w: i32,
    h: i32,
    px: &'a [u32],
}

#[cfg_attr(not(windows), allow(dead_code))]
#[derive(Clone, Copy, Debug, PartialEq)]
enum Mark {
    /// Health, stamina or the eye: the same colour is in the bar beside it.
    Known,
    /// A circle with something else in it.
    Other,
}

#[cfg_attr(not(windows), allow(dead_code))]
impl Piece<'_> {
    fn at(&self, x: f32, y: f32) -> Option<[i32; 3]> {
        let (x, y) = (x.round() as i32, y.round() as i32);
        (x >= 0 && y >= 0 && x < self.w && y < self.h).then(|| {
            let c = self.px[(y * self.w + x) as usize];
            [c >> 16 & 255, c >> 8 & 255, c & 255].map(|v| v as i32)
        })
    }

    /// What circle stands at a place, if one does; `k` is the screen's height
    /// over 1080.
    fn mark(&self, x: f32, y: f32, k: f32) -> Option<Mark> {
        // The dark face round the mark has one colour.
        let face = |i: usize| {
            let a = i as f32 * std::f32::consts::TAU / 16.0;
            self.at(x + 9.8 * k * a.cos(), y + 9.8 * k * a.sin()).is_some_and(|[r, g, b]| (35..85).contains(&r.max(g).max(b)) && r.max(g).max(b) - r.min(g).min(b) < 16)
        };
        // (The corners of a mark reach out to it here and there.)
        if (0..16).filter(|&i| face(i)).count() < 12 {
            return None;
        }
        let near = |c: [i32; 3], to: [i32; 3]| c.iter().zip(to).all(|(a, b)| (a - b).abs() < 45);
        let (mut bright, mut all) = (0, 0);
        let mut sum = [0; 3];
        for dy in -7..=7 {
            for dx in -7..=7 {
                let Some(c) = self.at(x + dx as f32 * k, y + dy as f32 * k).filter(|_| dx * dx + dy * dy <= 49) else { continue };
                all += 1;
                if c[0].max(c[1]).max(c[2]) > 140 {
                    bright += 1;
                    sum.iter_mut().zip(c).for_each(|(s, c)| *s += c);
                }
            }
        }
        if bright * 100 < all * 12 || bright * 100 > all * 85 {
            return None;
        }
        let own = sum.map(|s| s / bright);
        // (White words on a dark page are none of them.)
        let bar = own[0].max(own[1]).max(own[2]) - own[0].min(own[1]).min(own[2]) > 45 && (near(own, [0xf0, 0xa8, 0xc4]) || near(own, [0x6f, 0xe0, 0xd0]) || near(own, [0xa0, 0x84, 0xf0]));
        // (An empty end of a bar, or a part that flashes, is no reason.)
        let beside = (0..8).filter(|i| self.at(x + (21.0 + *i as f32) * k, y).is_some_and(|c| near(c, own))).count();
        Some(if bar && beside >= 6 { Mark::Known } else { Mark::Other })
    }

    /// The middle of the last of the game's circles that stand under one
    /// another, `hint` where the first was last. Ours may be in the
    /// picture of the screen, `ours` down: it is none of them.
    fn last(&self, k: f32, hint: Option<(f32, f32)>, ours: Option<f32>) -> Option<((f32, f32), (f32, f32))> {
        let known = |x: f32, y: f32| self.mark(x, y, k) == Some(Mark::Known);
        let first = hint.filter(|h| known(h.0, h.1)).or_else(|| {
            // The corner's rows first, then anywhere: others keep their screen's
            // edges farther in.
            let rows = (0..3).map(|i| (FIRST.0 * k, (FIRST.1 + NEXT * i as f32) * k));
            let all = (0..40).flat_map(|y| (0..30).map(move |x| ((16.0 + 2.0 * x as f32) * k, (16.0 + 2.0 * y as f32) * k)));
            rows.chain(all).find(|p| known(p.0, p.1)).map(|p| {
                // Its very middle.
                let fits: Vec<(f32, f32)> = (-4..=4).flat_map(|y| (-4..=4).map(move |x| (p.0 + x as f32, p.1 + y as f32))).filter(|q| known(q.0, q.1)).collect();
                let n = fits.len().max(1) as f32;
                (fits.iter().map(|q| q.0).sum::<f32>() / n, fits.iter().map(|q| q.1).sum::<f32>() / n)
            })
        })?;
        let mut last = first;
        loop {
            let y = last.1 + NEXT * k;
            match self.mark(last.0, y, k) {
                Some(Mark::Known) => last.1 = y,
                Some(Mark::Other) if ours.is_none_or(|o| (o - y).abs() > 3.0 * k) => last.1 = y,
                _ => break,
            }
        }
        Some((first, last))
    }
}

#[cfg(windows)]
mod shown {
    use super::super::window::{Reader, game_window, present_faded, proc, wide};
    use super::{FIRST, NEXT, PIECE, Piece, Shows, showing};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::{Duration, Instant};
    use windows_sys::Win32::Foundation::RECT;
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DispatchMessageW, GetForegroundWindow, MSG, PM_REMOVE, PeekMessageW, RegisterClassW, SW_HIDE, SW_SHOWNOACTIVATE, ShowWindow, TranslateMessage, WNDCLASSW,
        WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
    };

    static STARTED: AtomicBool = AtomicBool::new(false);

    pub(super) fn start() {
        if !STARTED.load(Ordering::Relaxed) && !STARTED.swap(true, Ordering::AcqRel) {
            let _ = std::thread::Builder::new().name("phonemod respect bar".into()).spawn(run);
        }
    }

    fn run() {
        let class = wide("phonemod-respectbar");
        // SAFETY: a window class and window of our own, used on this thread only.
        let hwnd = unsafe {
            let module = GetModuleHandleW(std::ptr::null());
            let wc = WNDCLASSW { lpfnWndProc: Some(proc), hInstance: module, lpszClassName: class.as_ptr(), ..std::mem::zeroed() };
            RegisterClassW(&wc);
            CreateWindowExW(
                WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW,
                class.as_ptr(), class.as_ptr(), WS_POPUP, 0, 0, 1, 1,
                std::ptr::null_mut(), std::ptr::null_mut(), module, std::ptr::null(),
            )
        };
        if hwnd.is_null() {
            tracing::warn!("respect bar: no window could be made");
            return;
        }
        let mut reader = Reader::default();
        let mut game: Option<(usize, RECT, Instant)> = None;
        let mut drawn: Option<((Shows, i32), (i32, i32, Vec<u32>))> = None;
        let mut first: Option<(f32, f32)> = None;
        // Where the circle of ours is on the screen, and where it was wanted last.
        let mut place: Option<(i32, i32)> = None;
        let mut before: Option<(i32, i32)> = None;
        let mut missed = 0u32;
        let mut fade = 0i32;
        let mut shown = false;
        let (mut told, mut looks, mut spent, mut looked) = (false, 0u32, Duration::ZERO, None::<Instant>);
        loop {
            // SAFETY: our thread's message queue.
            unsafe {
                let mut msg: MSG = std::mem::zeroed();
                while PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
            // SAFETY: a plain window query.
            let front = unsafe { GetForegroundWindow() } as usize;
            let what = showing().filter(|_| !crate::settings::shop::desk::is_open());
            if what.is_some() && game.is_none_or(|g| g.2.elapsed() > Duration::from_millis(1_000)) {
                game = game_window(hwnd).map(|(w, r)| (w as usize, r, Instant::now()));
            }
            let on = what.zip(game.filter(|g| g.0 == front));
            let mut want = None;
            if let Some(((_, alone), (_, r, _))) = on {
                // (A fade goes on between the looks.)
                if looked.is_some_and(|t| t.elapsed() < Duration::from_millis(if fade > 0 { 90 } else { 200 })) {
                    want = place.filter(|_| missed == 0);
                } else {
                    looked = Some(Instant::now());
                    let k = (r.bottom - r.top) as f32 / 1080.0;
                    let (w, h) = ((PIECE.0 * k) as i32, (PIECE.1 * k) as i32);
                    let begun = Instant::now();
                    let found = reader.read(r.left, r.top, w, h).and_then(|px| Piece { w, h, px }.last(k, first, place.map(|p| (p.1 - r.top) as f32)));
                    (looks, spent) = (looks + 1, spent + begun.elapsed());
                    if looks == 200 {
                        tracing::info!("respect bar: 200 looks, {:.2} ms each", spent.as_secs_f64() * 5.0);
                    }
                    if let Some((f, _)) = found {
                        if !told {
                            told = true;
                            tracing::info!("respect bar: the game's bars begin at {f:?}, ours goes under {:?}", found.map(|f| f.1));
                        }
                        first = Some(f);
                    }
                    let (fx, fy) = first.unwrap_or((FIRST.0 * k, FIRST.1 * k));
                    let at = found.map(|f| f.1).or_else(|| alone.then_some((fx, fy + 2.0 * NEXT * k))).map(|(x, y)| (r.left + x.round() as i32, r.top + (y + NEXT * k).round() as i32));
                    let same = |p: (i32, i32), q: (i32, i32)| (p.0 - q.0).abs() <= 1 && (p.1 - q.1).abs() <= 1;
                    // (Wanted twice at one place before it is drawn or moved.)
                    let settled = at.zip(before).is_some_and(|(a, b)| same(a, b));
                    before = at;
                    match at {
                        Some(at) if fade == 0 && settled => {
                            (place, missed) = (Some(at), 0);
                            want = place;
                        }
                        Some(at) if place.is_some_and(|p| same(p, at)) => {
                            missed = 0;
                            want = place;
                        }
                        // Somewhere else, or nowhere: one look may be wrong.
                        _ => {
                            missed += 1;
                            want = place.filter(|_| missed < 2 && fade > 0);
                        }
                    }
                }
            }
            let goal = if want.is_some() { 255 } else { 0 };
            let key = on.map(|((shows, _), (_, r, _))| (shows, r.bottom - r.top));
            let fresh = goal > 0 && key.is_some() && drawn.as_ref().map(|d| d.0) != key;
            if let Some(key) = key.filter(|_| fresh) {
                drawn = Some((key, larp_gpu::phonescreen::respect_bar(key.0.0, key.0.1, key.1)));
            }
            if fade != goal || fresh {
                fade = if goal > fade { (fade + 90).min(goal) } else { (fade - 110).max(goal) };
                if let (Some(((_, high), (w, h, px))), Some((x, y))) = (&drawn, place) {
                    let k = *high as f32 / 1080.0;
                    let m = larp_gpu::phonescreen::RESPECT_MIDDLE;
                    present_faded(hwnd, x - (m.0 * k).round() as i32, y - (m.1 * k).round() as i32, *w, *h, px, fade as u8);
                    if !shown && fade > 0 {
                        // SAFETY: our window.
                        unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
                        shown = true;
                    }
                }
                if fade == 0 {
                    // SAFETY: our window.
                    unsafe { ShowWindow(hwnd, SW_HIDE) };
                    shown = false;
                    place = None;
                }
            }
            std::thread::sleep(Duration::from_millis(match fade {
                1..=254 => 25,
                255 => 90,
                _ => 200,
            }));
        }
    }
}

/// The owner's screenshots, the top left 100 x 190 at 1080p ("<name>.rgb",
/// not kept here): what is found in each is printed.
#[test]
fn on_real_pictures() {
    let Ok(dir) = std::env::var("RESPECT_BAR_SHOTS") else { return };
    let mut all: Vec<_> = std::fs::read_dir(dir).unwrap().map(|f| f.unwrap().path()).filter(|p| p.extension().is_some_and(|e| e == "rgb")).collect();
    all.sort();
    for f in all {
        let raw = std::fs::read(&f).unwrap();
        let px: Vec<u32> = raw.chunks_exact(3).map(|c| u32::from(c[0]) << 16 | u32::from(c[1]) << 8 | u32::from(c[2])).collect();
        let begun = Instant::now();
        let found = Piece { w: 100, h: 190, px: &px }.last(1.0, None, None);
        println!("SHOT {} {found:?} {:?}", f.file_name().unwrap().to_string_lossy(), begun.elapsed());
    }
}

#[cfg(test)]
fn screen(k: f32, rows: &[(u32, bool)], from: (f32, f32)) -> Vec<u32> {
    let (w, h) = ((PIECE.0 * k) as i32, (PIECE.1 * k) as i32);
    (0..w * h)
        .map(|i| {
            let (x, y) = ((i % w) as f32 / k, (i / w) as f32 / k);
            for (n, &(rgb, bar)) in rows.iter().enumerate() {
                let (dx, dy) = (x - from.0, y - from.1 - NEXT * n as f32);
                if dx.abs() < 5.0 && dy.abs() < 5.0 || bar && (18.0..50.0).contains(&dx) && dy.abs() < 7.0 {
                    return rgb;
                } else if dx.hypot(dy) < 12.0 {
                    return 0x3a3a3a;
                }
            }
            0x506050
        })
        .collect()
}

#[test]
fn it_goes_under_the_last_of_the_games_bars() {
    const ALL: [(u32, bool); 3] = [(0xf0a8c4, true), (0x6fe6d0, true), (0xa080ff, true)];
    for k in [1.0f32, 4.0 / 3.0, 2.0] {
        let (w, h) = ((PIECE.0 * k) as i32, (PIECE.1 * k) as i32);
        let look = |rows: &[(u32, bool)], from: (f32, f32)| Piece { w, h, px: &screen(k, rows, from) }.last(k, None, Some((from.1 + 90.0) * k)).map(|f| f.1);
        for from in [FIRST, (58.0, 50.0)] {
            for n in 1..=3 {
                let (x, y) = look(&ALL[..n], from).unwrap();
                let wants = (from.0 * k, (from.1 + NEXT * (n - 1) as f32) * k);
                assert!((x - wants.0).abs() < 2.0 * k && (y - wants.1).abs() < 2.0 * k, "{k} {n}: {x} {y}");
            }
            // Ours, if the picture of the screen has it, is none of the game's;
            // another of the game's own is.
            let four = |n: usize| {
                let mut rows = ALL[..n].to_vec();
                rows.push((0xd0d4d8, false));
                look(&rows, from).unwrap().1
            };
            assert!((four(3) - (from.1 + 60.0) * k).abs() < 2.0 * k && (four(2) - (from.1 + 60.0) * k).abs() < 2.0 * k);
        }
        // No bars: nothing.
        assert_eq!(look(&[], FIRST), None);
        assert_eq!(look(&[(0xf0a8c4, false)], FIRST), None);
        assert_eq!(look(&[(0xf4f4f4, true)], FIRST), None);
    }
}

#[test]
fn a_change_shows_by_itself_but_a_loaded_save_does_not() {
    set(1, 12);
    assert_eq!(showing(), Some(((1, 12), false)));
    set(1, 13);
    set(1, 13);
    assert_eq!(showing(), Some(((1, 13), true)));
}
