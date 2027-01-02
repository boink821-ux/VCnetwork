//! The Bank of Hialeah's money as a third line under the game's own two, for
//! BuckMe and the wallet (the owner, 2026-12-31). The game has no script call
//! that says when those show or how far down they stand (stars push them), so
//! it is looked at: after a press that can bring them up, a small piece of the
//! screen's top right is read a few times a second, in this thread of our own,
//! for the wallet's green mark 38 under the BuckMe's purple one. Ours stands
//! under them just as long as they are there. Nothing is read otherwise.
//!
//! The bag of a job (shopcargo.rs) has the line after the bank's (the owner,
//! 2027-01-01: "make sure it doesnt clash with the bank of hiealeah of stash
//! value"). While its sum goes up it shows without the game's lines too, where
//! it would stand under them.

use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

/// The bank's, and the bag's: its worth, and how full it is (0 to 100).
type Sums = (Option<i64>, Option<(i64, u8)>);
/// (And whether the bag's line is to show by itself.)
static MONEY: Mutex<Option<(Sums, bool, Instant)>> = Mutex::new(None);
/// Without news for so long there is no player (or the game loads).
const STALE: Duration = Duration::from_secs(3);
/// Looked for so long after a press, in ms, and so long after it was last seen.
const LOOK_MS: u64 = 4_000;
static UNTIL: AtomicU64 = AtomicU64::new(0);

fn clock() -> u64 {
    static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_millis() as u64
}

/// What there is to show, told again and again while he plays; see `STALE`.
/// `alone`: the bag's line also without the game's.
pub fn set(bank: Option<i64>, bag: Option<(i64, u8)>, alone: bool) {
    *MONEY.lock().unwrap_or_else(|e| e.into_inner()) = Some(((bank, bag), alone && bag.is_some(), Instant::now()));
    if alone {
        pressed();
    }
    #[cfg(windows)]
    shown::start();
}

/// A button is down that can bring the game's lines up.
pub fn pressed() {
    UNTIL.store(clock() + LOOK_MS, Ordering::Relaxed);
}

#[cfg_attr(not(windows), allow(dead_code))]
fn money() -> Option<(Sums, bool)> {
    MONEY.lock().unwrap_or_else(|e| e.into_inner()).filter(|n| n.2.elapsed() < STALE).map(|n| (n.0, n.1))
}

/// Where the wallet's mark would be for the bag's line alone, from the screen's
/// top right corner at 1080p: with the stars, the clothes' mark, the game's two
/// lines and the bank's above it, so that it covers none of them.
#[cfg_attr(not(windows), allow(dead_code))]
const ALONE: (f32, f32) = (49.0, 195.0);
/// The game's lines not seen for so long: they are not there.
#[cfg_attr(not(windows), allow(dead_code))]
const NOT_THERE: Duration = Duration::from_millis(600);

/// The middle of `rows` lines of ours under the wallet's mark, or under the
/// game's third line.
#[cfg_attr(not(windows), allow(dead_code))]
fn down(row: f32, rows: usize, third: bool) -> f32 {
    row * ((rows + 1) as f32 / 2.0 + if third { 1.0 } else { 0.0 })
}

/// A piece of the screen: 0x00RRGGBB, from the top.
#[cfg_attr(not(windows), allow(dead_code))]
struct Piece<'a> {
    w: i32,
    h: i32,
    px: &'a [u32],
}

/// The middle of the wallet's mark in it, if the game's two lines are there;
/// `k` is the screen's height over 1080.
#[cfg_attr(not(windows), allow(dead_code))]
fn wallet(p: &Piece<'_>, k: f32) -> Option<(i32, i32)> {
    let n = |v: f32| (v * k).round() as i32;
    let part = |c: u32| ((c >> 16 & 255) as i32, (c >> 8 & 255) as i32, (c & 255) as i32);
    let green = |c| { let (r, g, b) = part(c); g > 110 && g > r + 35 && g > b + 35 };
    let purple = |c| { let (r, g, b) = part(c); b > 110 && r > g + 25 && b > g + 50 && b > r };
    // How many there are up and left of each place.
    let sums = |is: &dyn Fn(u32) -> bool| {
        let mut s = vec![0i32; ((p.w + 1) * (p.h + 1)) as usize];
        for y in 0..p.h {
            let mut row = 0;
            for x in 0..p.w {
                row += i32::from(is(p.px[(y * p.w + x) as usize]));
                s[((y + 1) * (p.w + 1) + x + 1) as usize] = s[(y * (p.w + 1) + x + 1) as usize] + row;
            }
        }
        s
    };
    let (green, purple) = (sums(&green), sums(&purple));
    let within = |s: &[i32], x: i32, y: i32, hw: i32, hh: i32| {
        let (x0, y0, x1, y1) = (x - hw, y - hh, x + hw + 1, y + hh + 1);
        if x0 < 0 || y0 < 0 || x1 > p.w || y1 > p.h {
            return 0;
        }
        let at = |x: i32, y: i32| s[(y * (p.w + 1) + x) as usize];
        at(x1, y1) + at(x0, y0) - at(x1, y0) - at(x0, y1)
    };
    let (gw, gh, pw) = (n(6.0), n(4.0), n(7.0));
    let (all_green, all_purple) = ((2 * gw + 1) * (2 * gh + 1), (2 * pw + 1) * (2 * pw + 1));
    // The places that fit best; the middle of them.
    let mut best = (0, [0i32; 4]);
    for y in n(45.0)..p.h - gh {
        for x in pw..p.w - pw {
            let (g, b) = (within(&green, x, y, gw, gh), within(&purple, x, y - n(38.0), pw, pw));
            // (The marks are thin things on a dark face: neither fills its
            // box, as leaves or a sign's paint would.)
            if g * 100 < all_green * 45 || g * 100 > all_green * 92 || b * 100 < all_purple * 18 || b * 100 > all_purple * 70 {
                continue;
            }
            match (4 * g + b).cmp(&best.0) {
                std::cmp::Ordering::Greater => best = (4 * g + b, [x, x, y, y]),
                std::cmp::Ordering::Equal => best.1 = [best.1[0].min(x), best.1[1].max(x), best.1[2].min(y), best.1[3].max(y)],
                std::cmp::Ordering::Less => {}
            }
        }
    }
    (best.0 > 0).then(|| ((best.1[0] + best.1[1]) / 2, (best.1[2] + best.1[3]) / 2))
}

/// What stands in the row under the wallet, whose mark is at `at`.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(not(windows), allow(dead_code))]
enum Under {
    Nothing,
    /// The game's own third line, in teal: a stash, a bag or a trunk (the owner,
    /// 2027-01-01: "the stash value over laps the new bank icon").
    Stash,
    /// Our own line, if the picture of the screen has it: nothing is known then.
    Ours,
}

#[cfg_attr(not(windows), allow(dead_code))]
fn under(p: &Piece<'_>, k: f32, at: (i32, i32)) -> Under {
    let y = at.1 + (38.0 * k).round() as i32;
    let (mut mark, mut pink, mut face, mut dark) = (0, 0, 0, 0);
    let (mut inner, mut outer) = (0, 0);
    let r = (12.0 * k).round() as i32;
    for dy in -r..=r {
        for dx in -r..=r {
            let (px, py) = (at.0 + dx, y + dy);
            if px < 0 || py < 0 || px >= p.w || py >= p.h {
                continue;
            }
            let c = p.px[(py * p.w + px) as usize];
            let (r, g, b) = ((c >> 16 & 255) as i32, (c >> 8 & 255) as i32, (c & 255) as i32);
            let far = (dx as f32).hypot(dy as f32) / k;
            if far <= 7.0 {
                inner += 1;
                mark += i32::from(g > 110 && b > 100 && g > r + 50 && b > r + 50);
                pink += i32::from(r > 130 && r > g + 60 && r > b + 35);
            } else if (9.5..=11.5).contains(&far) {
                outer += 1;
                // (The dark face round the mark: no sea and no sky has it.)
                face += i32::from(r.max(g).max(b) < 110);
                dark += i32::from((r - b).abs() < 60);
            }
        }
    }
    if outer == 0 || face.min(dark) * 100 < outer * 80 {
        Under::Nothing
    } else if mark * 100 >= inner * 22 {
        Under::Stash
    } else if pink * 100 >= inner * 15 {
        Under::Ours
    } else {
        Under::Nothing
    }
}

#[cfg(windows)]
mod shown {
    use super::super::window::{Reader, game_window, present_faded, proc, wide};
    use super::{ALONE, LOOK_MS, NOT_THERE, Piece, Sums, UNTIL, Under, clock, down, money, pressed, under, wallet};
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
            let _ = std::thread::Builder::new().name("phonemod bank line".into()).spawn(run);
        }
    }

    /// Tab, Z and the arrow keys: the keyboard's ways to the wheel, the map
    /// and the phone.
    fn keys() -> bool {
        #[link(name = "user32")]
        unsafe extern "system" {
            fn GetAsyncKeyState(key: i32) -> i16;
        }
        // SAFETY: a plain query of the keyboard.
        [0x09, 0x5a, 0x25, 0x26, 0x27, 0x28].into_iter().any(|k| unsafe { GetAsyncKeyState(k) } < 0)
    }

    fn run() {
        let class = wide("phonemod-bankline");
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
            tracing::warn!("bank line: no window could be made");
            return;
        }
        let mut reader = Reader::default();
        let mut game: Option<(usize, RECT, Instant)> = None;
        // The line's picture, and where the game's wallet stands on the screen.
        let mut drawn: Option<((Sums, i32), (i32, i32, Vec<u32>))> = None;
        let mut last_seen: Option<Instant> = None;
        // (And whether the game has a third line there: ours is the fourth then.)
        let mut place: Option<(i32, i32, bool)> = None;
        let mut before: Option<(i32, i32, bool)> = None;
        let (mut told_stash, mut told_ours) = (false, false);
        let mut fade = 0i32;
        let mut shown = false;
        let (mut told, mut looks, mut spent, mut blank, mut told_blank) = (false, 0u32, Duration::ZERO, 0u32, false);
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
            if game.is_some_and(|g| g.0 == front) && keys() {
                pressed();
            }
            let looking = clock() < UNTIL.load(Ordering::Relaxed);
            let sum = money().filter(|_| looking && !crate::settings::shop::desk::is_open());
            if (sum.is_some() || game.is_none()) && game.is_none_or(|g| g.2.elapsed() > Duration::from_millis(1_000)) {
                game = game_window(hwnd).map(|(w, r)| (w as usize, r, Instant::now()));
            }
            let mut seen = None;
            if let (Some((mut sum, alone)), Some((_, r, _))) = (sum, game.filter(|g| g.0 == front)) {
                let high = r.bottom - r.top;
                let k = high as f32 / 1080.0;
                // (Wide enough for the picture's safe zone, high enough for the stars.)
                let (w, h) = ((120.0 * k) as i32, (300.0 * k) as i32);
                let begun = Instant::now();
                if let Some(px) = reader.read(r.right - w, r.top, w, h) {
                    let p = Piece { w, h, px };
                    seen = wallet(&p, k).map(|at| {
                        let third = match under(&p, k, at) {
                            Under::Stash => true,
                            Under::Nothing => false,
                            Under::Ours => {
                                if !told_ours {
                                    told_ours = true;
                                    tracing::info!("bank line: it sees itself in the picture of the screen");
                                }
                                place.is_some_and(|p| p.2)
                            }
                        };
                        (r.right - w + at.0, r.top + at.1, third)
                    });
                    blank = if px.iter().all(|&c| c & 0xff_ffff == 0) { blank + 1 } else { 0 };
                }
                (looks, spent) = (looks + 1, spent + begun.elapsed());
                if looks == 100 {
                    tracing::info!("bank line: 100 looks, {:.2} ms each", spent.as_secs_f64() * 10.0);
                }
                if blank == 200 && !told_blank {
                    told_blank = true;
                    tracing::warn!("bank line: the screen reads as black, so the game's money lines can't be seen");
                }
                if seen.is_some() {
                    last_seen = Some(Instant::now());
                } else if alone && last_seen.is_none_or(|t| t.elapsed() > NOT_THERE) {
                    sum.0 = None;
                    seen = Some((r.right - (ALONE.0 * k).round() as i32, r.top + (ALONE.1 * k).round() as i32, false));
                }
                if let Some(at) = seen {
                    if !told && sum.0.is_some() {
                        told = true;
                        tracing::info!("bank line: the game's wallet stands at {at:?} of {r:?}", r = (r.left, r.top, r.right, r.bottom));
                    }
                    // For as long as they are there.
                    UNTIL.fetch_max(clock() + LOOK_MS / 2, Ordering::Relaxed);
                    if at.2 && !told_stash {
                        told_stash = true;
                        tracing::info!("bank line: the game's stash line is there, ours goes under it");
                    }
                    let same = |p: (i32, i32, bool)| (p.0 - at.0).abs() <= 1 && (p.1 - at.1).abs() <= 1 && p.2 == at.2;
                    // (Somewhere else now: gone there first, then shown anew.)
                    let moved = fade > 0 && place.is_some_and(|p| !same(p));
                    if moved {
                        fade = 1;
                    } else if fade == 0 {
                        place = Some(at);
                    }
                    let key = (sum, high);
                    if !moved && drawn.as_ref().is_none_or(|d| d.0 != key) {
                        drawn = Some((key, larp_gpu::phonescreen::money_lines(sum.0, sum.1, high)));
                        fade = fade.min(254);
                    }
                    // (Seen so twice before it is drawn: the game's lines come up
                    // together, but not all of them at once.)
                    let settled = before.is_some_and(same);
                    before = Some(at);
                    if moved || fade == 0 && !settled {
                        seen = None;
                    }
                } else {
                    before = None;
                }
            }
            let want = if seen.is_some() { 255 } else { 0 };
            if fade != want {
                fade = if want > fade { (fade + 110).min(want) } else { (fade - 130).max(want) };
                if let (Some(((sums, high), (w, h, px))), Some((x, y, third))) = (&drawn, place) {
                    let k = *high as f32 / 1080.0;
                    let (left, row) = larp_gpu::phonescreen::BANK_LINE_FROM_WALLET;
                    let down = down(row, usize::from(sums.0.is_some()) + usize::from(sums.1.is_some()), third);
                    present_faded(hwnd, x + (left * k).round() as i32 - w, y + (down * k).round() as i32 - h / 2, *w, *h, px, fade as u8);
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
            std::thread::sleep(Duration::from_millis(match (fade, looking) {
                (1..=254, _) => 25,
                (_, true) => 60,
                _ => 100,
            }));
        }
    }
}

#[cfg(test)]
fn screen(k: f32, down: f32) -> (i32, i32, Vec<u32>) {
    let (w, h) = ((120.0 * k) as i32, (300.0 * k) as i32);
    let mut px = vec![0x50_6050u32; (w * h) as usize];
    let mut fill = |x: f32, y: f32, hw: f32, hh: f32, rgb: u32| {
        for py in ((y - hh) * k) as i32..((y + hh) * k) as i32 {
            for q in ((x - hw) * k) as i32..((x + hw) * k) as i32 {
                px[(py * w + q) as usize] = rgb;
            }
        }
    };
    for (y, rgb) in [(down - 38.0, 0xc080ff), (down, 0x7ddc7d)] {
        fill(71.0, y, 17.0, 17.0, 0x33_3333);
        fill(71.0, y, 5.5, 4.5, rgb);
    }
    // The wallet's flap.
    fill(74.0, down, 1.5, 1.5, 0x33_3333);
    (w, h, px)
}

#[test]
fn the_games_wallet_is_found_with_stars_and_without() {
    for k in [1.0, 4.0 / 3.0, 2.0] {
        for down in [82.0, 157.0] {
            let (w, h, px) = screen(k, down);
            let at = wallet(&Piece { w, h, px: &px }, k).unwrap();
            assert!((at.0 as f32 - 71.0 * k).abs() < 2.5 && (at.1 as f32 - down * k).abs() < 2.5, "{k} {down}: {at:?}");
            // BuckMe alone (a payment), the wallet alone, a green wall: no line.
            let but = |from: f32, to: f32| px.iter().enumerate().map(|(i, &c)| if (from * k..to * k).contains(&(i as f32 / w as f32)) { 0x33_3333 } else { c }).collect::<Vec<_>>();
            assert_eq!(wallet(&Piece { w, h, px: &but(down - 10.0, down + 10.0) }, k), None);
            assert_eq!(wallet(&Piece { w, h, px: &but(down - 50.0, down - 28.0) }, k), None);
            assert_eq!(wallet(&Piece { w, h, px: &vec![0x40_c040; px.len()] }, k), None);
        }
    }
}

#[test]
fn the_games_stash_line_is_told_from_ours_and_from_the_sea() {
    for k in [1.0, 4.0 / 3.0, 2.0] {
        let (w, h, px) = screen(k, 82.0);
        let with = |face: u32, mark: u32| {
            let mut px = px.clone();
            for (half, c) in [(17.0, face), (5.5, mark)] {
                for y in ((120.0 - half) * k) as i32..((120.0 + half) * k) as i32 {
                    for x in ((71.0 - half) * k) as i32..((71.0 + half) * k) as i32 {
                        px[(y * w + x) as usize] = c;
                    }
                }
            }
            let p = Piece { w, h, px: &px };
            under(&p, k, wallet(&p, k).unwrap())
        };
        assert_eq!(with(0x33_3333, 0x33e0d0), Under::Stash);
        assert_eq!(with(0x33_3333, 0xff7a90), Under::Ours);
        assert_eq!([with(0x40b0d0, 0x40b0d0), with(0x33_3333, 0x33_3333), with(0x50_6050, 0x50_6050)], [Under::Nothing; 3]);
    }
}

/// On real pictures of the game, which aren't kept here: raw files
/// "<name>-<w>x<h>.rgb" of the screen's top right, 120 wide and 300 high at
/// 1080p; what is found in each is printed.
#[test]
fn on_real_pictures() {
    let Ok(dir) = std::env::var("BANK_LINE_SHOTS") else { return };
    let mut all: Vec<_> = std::fs::read_dir(dir).unwrap().map(|f| f.unwrap().path()).filter(|p| p.extension().is_some_and(|e| e == "rgb")).collect();
    all.sort();
    for f in all {
        let raw = std::fs::read(&f).unwrap();
        for (i, one) in raw.chunks_exact(120 * 300 * 3).enumerate() {
            let px: Vec<u32> = one.chunks_exact(3).map(|c| u32::from(c[0]) << 16 | u32::from(c[1]) << 8 | u32::from(c[2])).collect();
            let p = Piece { w: 120, h: 300, px: &px };
            let at = wallet(&p, 1.0);
            println!("{} {i} {at:?} {:?}", f.file_name().unwrap().to_string_lossy(), at.map(|at| under(&p, 1.0, at)));
        }
    }
}

#[test]
fn each_line_has_its_own_place() {
    // (The wallet's mark at 0: the game's stash at 38, ours after it.)
    assert_eq!([down(38.0, 1, false), down(38.0, 1, true), down(38.0, 2, false), down(38.0, 2, true)], [38.0, 76.0, 57.0, 95.0]);
    // Alone the bag stands where it does under all of the game's own.
    assert_eq!(ALONE.1 + down(38.0, 1, false), 157.0 + 2.0 * 38.0);
}
