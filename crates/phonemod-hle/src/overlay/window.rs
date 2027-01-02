//! The panels in a window of the DLL's own (see the parent module).

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    AC_SRC_ALPHA, AC_SRC_OVER, BI_RGB, BITMAPINFO, BitBlt, HBITMAP, HDC, HGDIOBJ, SRCCOPY, BITMAPINFOHEADER, BLENDFUNCTION, ClientToScreen, CreateCompatibleDC,
    CreateDIBSection, CreateFontW, DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC, ReleaseDC, SelectObject, SetBkMode,
    SetTextColor, TRANSPARENT, TextOutW,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::GetCurrentProcessId;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, EnumWindows, GetClientRect, GetWindowThreadProcessId, IsWindowVisible,
    GWLP_HWNDPARENT, GetWindowLongPtrW, MSG, PM_REMOVE, PeekMessageW, PostMessageW, RegisterClassW, SW_HIDE, SetWindowLongPtrW, SW_SHOWNOACTIVATE, ShowWindow, TranslateMessage, ULW_ALPHA,
    UpdateLayeredWindow, WNDCLASSW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT,
    WS_POPUP,
};

use super::{ALPHA, Band, Content, CELL_H, CELL_W, DUMP, GENERATION, PAD, Panel, Tone, WANT, dump_bmp, text_of};


static STARTED: AtomicBool = AtomicBool::new(false);

pub(crate) fn start() {
    if STARTED.swap(true, Ordering::AcqRel) {
        return;
    }
    let _ = std::thread::Builder::new().name("phonemod overlay".into()).spawn(window_thread);
}

pub(super) fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

/// The game's window, once found (the panel is owned by it).
static GAME: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

pub(super) unsafe extern "system" fn proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    const WM_CLOSE: u32 = 0x0010;
    const WM_SYSCOMMAND: u32 = 0x0112;
    const SC_CLOSE: usize = 0xF060;
    // A close meant for the game that reached the panel (run 402: a tool took
    // the topmost panel for the process's main window) goes on to the game,
    // and the panel stays.
    if msg == WM_CLOSE || (msg == WM_SYSCOMMAND && w & 0xfff0 == SC_CLOSE) {
        let game = GAME.load(Ordering::Relaxed);
        if game != 0 {
            // SAFETY: posting a close to the game's own window.
            unsafe { PostMessageW(game as HWND, WM_SYSCOMMAND, SC_CLOSE, 0) };
        }
        return 0;
    }
    // SAFETY: the default handling of our own window's messages.
    unsafe { DefWindowProcW(hwnd, msg, w, l) }
}

/// The largest visible top-level window of this process other than `ours`:
/// the game's. Its client area on the screen.
fn game_rect(ours: HWND) -> Option<RECT> {
    game_window(ours).map(|g| g.1)
}

/// The same, with the window itself.
pub(super) fn game_window(ours: HWND) -> Option<(HWND, RECT)> {
    struct Find {
        ours: HWND,
        best: Option<(i64, HWND)>,
    }
    unsafe extern "system" fn each(hwnd: HWND, data: LPARAM) -> i32 {
        // SAFETY: `data` is the `Find` passed below.
        let f = unsafe { &mut *(data as *mut Find) };
        let mut pid = 0u32;
        // SAFETY: plain window queries.
        unsafe {
            GetWindowThreadProcessId(hwnd, &mut pid);
            if pid == GetCurrentProcessId() && hwnd != f.ours && IsWindowVisible(hwnd) != 0 {
                let mut r: RECT = std::mem::zeroed();
                GetClientRect(hwnd, &mut r);
                let area = i64::from(r.right - r.left) * i64::from(r.bottom - r.top);
                if f.best.is_none_or(|(a, _)| area > a) {
                    f.best = Some((area, hwnd));
                }
            }
        }
        1
    }
    let mut f = Find { ours, best: None };
    // SAFETY: the callback only reads windows; `f` outlives the call.
    unsafe { EnumWindows(Some(each), &mut f as *mut Find as LPARAM) };
    let (_, hwnd) = f.best?;
    // Owned by the game's window: never taken for the process's main window
    // (an owned window is not), and kept above the game.
    // (Each window of ours asks its own: there are two.)
    GAME.store(hwnd as usize, Ordering::Relaxed);
    // SAFETY: reading our own window's owner.
    if unsafe { GetWindowLongPtrW(ours, GWLP_HWNDPARENT) } != hwnd as isize {
        // SAFETY: setting our own window's owner.
        unsafe { SetWindowLongPtrW(ours, GWLP_HWNDPARENT, hwnd as isize) };
    }
    let mut r: RECT = unsafe { std::mem::zeroed() };
    let mut p = POINT { x: 0, y: 0 };
    // SAFETY: plain window queries.
    unsafe {
        GetClientRect(hwnd, &mut r);
        ClientToScreen(hwnd, &mut p);
    }
    Some((hwnd, RECT { left: p.x, top: p.y, right: p.x + r.right, bottom: p.y + r.bottom }))
}

/// Reads small pieces of the screen, with GDI objects kept between.
#[derive(Default)]
pub(super) struct Reader {
    made: Option<Made>,
    px: Vec<u32>,
}

struct Made {
    dc: HDC,
    dib: HBITMAP,
    old: HGDIOBJ,
    bits: *const u32,
    size: (i32, i32),
}

impl Reader {
    /// The screen from `x`, `y` on: 0x..RRGGBB, from the top.
    pub(super) fn read(&mut self, x: i32, y: i32, w: i32, h: i32) -> Option<&[u32]> {
        if self.made.as_ref().is_some_and(|m| m.size != (w, h)) {
            self.free();
        }
        // SAFETY: GDI objects of our own, freed in `free`; the DIB holds w * h
        // pixels of 4 bytes.
        unsafe {
            let screen = GetDC(std::ptr::null_mut());
            if self.made.is_none() {
                let dc = CreateCompatibleDC(screen);
                let mut info: BITMAPINFO = std::mem::zeroed();
                info.bmiHeader = BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: w,
                    biHeight: -h,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB,
                    ..std::mem::zeroed()
                };
                let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
                let dib = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, std::ptr::null_mut(), 0);
                if dib.is_null() || bits.is_null() {
                    DeleteDC(dc);
                } else {
                    self.made = Some(Made { dc, dib, old: SelectObject(dc, dib), bits: bits.cast(), size: (w, h) });
                }
            }
            let done = self.made.as_ref().is_some_and(|m| BitBlt(m.dc, 0, 0, w, h, screen, x, y, SRCCOPY) != 0);
            ReleaseDC(std::ptr::null_mut(), screen);
            let m = self.made.as_ref().filter(|_| done)?;
            windows_sys::Win32::Graphics::Gdi::GdiFlush();
            self.px.clear();
            self.px.extend_from_slice(std::slice::from_raw_parts(m.bits, (w * h) as usize));
        }
        Some(&self.px)
    }

    fn free(&mut self) {
        if let Some(m) = self.made.take() {
            // SAFETY: made in `read`, used nowhere else.
            unsafe {
                SelectObject(m.dc, m.old);
                DeleteObject(m.dib);
                DeleteDC(m.dc);
            }
        }
    }
}

fn color(tone: Tone) -> u32 {
    // COLORREF is 0x00BBGGRR.
    match tone {
        Tone::Heading => 0x00ff_ffff,
        Tone::Text => 0x00dc_dcdc,
        Tone::Value => 0x00c8_c832, // the app's teal
        Tone::Dim => 0x0096_9696,
        Tone::Now => 0x00f0_f0f0,
        Tone::Later => 0x0078_c8f0,
        Tone::Rgb([r, g, b]) => u32::from_le_bytes([r, g, b, 0]),
    }
}

/// Draws `panel` into premultiplied BGRA pixels: (width, height, pixels).
fn render(panel: &Panel) -> (i32, i32, Vec<u32>) {
    render_cells(panel, CELL_W, CELL_H)
}

/// `render` at another character cell size (the phone's screen is 512 wide).
pub fn render_cells(panel: &Panel, cell_w: i32, cell_h: i32) -> (i32, i32, Vec<u32>) {
    let w = i32::from(panel.columns) * cell_w + 2 * PAD;
    let h = panel.rows.len() as i32 * cell_h + 2 * PAD;
    let mut pixels = vec![0u32; (w * h) as usize];
    // SAFETY: GDI on a memory DC and a DIB of our own, freed below.
    unsafe {
        let screen = GetDC(std::ptr::null_mut());
        let dc = CreateCompatibleDC(screen);
        let mut info: BITMAPINFO = std::mem::zeroed();
        info.bmiHeader = BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            ..std::mem::zeroed()
        };
        let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
        let dib = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, std::ptr::null_mut(), 0);
        let old_bmp = SelectObject(dc, dib);
        let px = std::slice::from_raw_parts_mut(bits as *mut u32, (w * h) as usize);
        // Background and bands (0x00RRGGBB in the DIB).
        px.fill(0x0016_1a1e);
        for (r, row) in panel.rows.iter().enumerate() {
            let y0 = PAD + r as i32 * cell_h;
            let fill = match row.band {
                Band::Selected => Some((0x0030_3a40, 0, cell_h)),
                Band::Title => Some((0x0022_282c, 0, cell_h)),
                Band::Rule => Some((0x0040_4448, cell_h / 2, cell_h / 2 + 1)),
                Band::Plain => None,
            };
            if let Some((c, from, to)) = fill {
                for y in (y0 + from)..(y0 + to).min(h) {
                    px[(y * w + PAD / 2) as usize..(y * w + w - PAD / 2) as usize].fill(c);
                }
            }
        }
        let face = wide("Consolas");
        let font = CreateFontW(-(cell_h - 6), 0, 0, 0, 400, 0, 0, 0, 0, 0, 0, 5, 0, face.as_ptr());
        let old_font = SelectObject(dc, font);
        SetBkMode(dc, TRANSPARENT as i32);
        for (r, row) in panel.rows.iter().enumerate() {
            for s in &row.spans {
                SetTextColor(dc, color(s.tone));
                let text: Vec<u16> = s.text.encode_utf16().collect();
                TextOutW(dc, PAD + i32::from(s.column) * cell_w, PAD + r as i32 * cell_h + 3, text.as_ptr(), text.len() as i32);
            }
        }
        pixels.copy_from_slice(px);
        SelectObject(dc, old_font);
        DeleteObject(font);
        SelectObject(dc, old_bmp);
        DeleteObject(dib);
        DeleteDC(dc);
        ReleaseDC(std::ptr::null_mut(), screen);
    }
    // GDI leaves alpha at 0: one opacity for the whole panel, premultiplied.
    for p in &mut pixels {
        let (r, g, b) = ((*p >> 16) & 0xff, (*p >> 8) & 0xff, *p & 0xff);
        *p = ALPHA << 24 | (r * ALPHA / 255) << 16 | (g * ALPHA / 255) << 8 | (b * ALPHA / 255);
    }
    (w, h, pixels)
}

fn window_thread() {
    let class = wide("phonemod-panel");
    // SAFETY: a window class and window of our own, used on this thread only.
    let hwnd = unsafe {
        let module = GetModuleHandleW(std::ptr::null());
        let wc = WNDCLASSW { lpfnWndProc: Some(proc), hInstance: module, lpszClassName: class.as_ptr(), ..std::mem::zeroed() };
        RegisterClassW(&wc);
        CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW,
            class.as_ptr(),
            class.as_ptr(),
            WS_POPUP,
            0,
            0,
            1,
            1,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            module,
            std::ptr::null(),
        )
    };
    if hwnd.is_null() {
        tracing::warn!("overlay: no window could be made; the shop page is not drawn");
        return;
    }
    let dump = DUMP.get().map(|d| d.display().to_string());
    let (mut drawn, mut shown, mut dumped) = (u64::MAX, false, 0u64);
    let mut last: Option<(i32, i32, Vec<u32>)> = None;
    let mut ticks = 0u32;
    let mut last_page = None;
    let mut held_was = 0;
    let mut lines_for = 0;
    // Where the computer's screen was put last.
    let mut desk_at = [0i32; 4];
    loop {
        let mut msg: MSG = unsafe { std::mem::zeroed() };
        // SAFETY: our thread's message queue.
        while unsafe { PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_REMOVE) } != 0 {
            unsafe {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        let generation = GENERATION.load(Ordering::Acquire);
        let frame = larp_gpu::phonescreen::window_frame(std::env::var_os("PHONEMOD_WINDOW").is_some());
        // (A computer nobody keeps any more is not over the game.)
        let frame = frame.filter(|f| !f.wide || crate::settings::shop::desk::is_open());
        let pause = if frame.as_ref().is_some_and(|f| f.wide) { 8 } else { 30 };
        let page_id = frame.as_ref().map(|f| f.number);
        let changed = page_id != last_page;
        // (In twenty steps, so nothing is drawn anew while Y is not held.)
        let held = (crate::settings::menu::hold_progress() * 20.0) as i32;
        let filling = held != held_was;
        held_was = held;
        last_page = page_id;
        ticks = ticks.wrapping_add(1);
        // Redraw on a change, and follow the game's window every half second.
        if changed || filling || generation != drawn || (shown && ticks % 16 == 0) {
            if let Some(frame) = frame {
                if let (true, Some(game)) = (frame.wide, game_rect(hwnd)) {
                    let (gw, gh) = ((game.right - game.left).max(2), (game.bottom - game.top).max(2));
                    // As large as fits, 16 to 9.
                    let (w, h) = if gw * 9 > gh * 16 { (gh * 16 / 9, gh) } else { (gw, gw * 9 / 16) };
                    let at = [game.left + (gw - w) / 2, game.top + (gh - h) / 2, w, h];
                    if changed || desk_at != at {
                        let begun = std::time::Instant::now();
                        let px = fitted(&frame.rgba, w, h);
                        let scaled = begun.elapsed().as_millis();
                        present(hwnd, at[0], at[1], w, h, &px);
                        if desk_at != at {
                            tracing::info!("overlay: the computer's screen, {w}x{h}: page drawn in {} ms, made to fit in {scaled}, shown in {}", larp_gpu::phonescreen::slowest(), begun.elapsed().as_millis() - scaled);
                        }
                        desk_at = at;
                        last = None;
                    }
                    if !shown {
                        // SAFETY: our window.
                        unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
                        shown = true;
                    }
                    drawn = generation;
                } else if let (false, Some(game)) = (frame.wide, game_rect(hwnd)) {
                    desk_at = [0; 4];
                    let h = ((game.bottom - game.top - 32).min(1024) & !1).max(2);
                    let w = h / 2;
                    if changed || last.as_ref().is_none_or(|r| r.1 != h) {
                        let mut px = Vec::with_capacity((w * h) as usize);
                        for y in 0..h {
                            let row = (y * 1024 / h) * 512;
                            for x in 0..w {
                                let [r, g, b, _] = frame.rgba[(row + x * 512 / w) as usize];
                                px.push(u32::from_le_bytes([b, g, r, 255]));
                            }
                        }
                        if let Some(folder) = &dump {
                            dumped += 1;
                            dump_bmp(folder, dumped, w, h, &px);
                        }
                        last = Some((w, h, px));
                    }
                    if let Some((_, _, px)) = &last {
                        present(hwnd, game.left + (game.right - game.left - w)/2, game.top + (game.bottom - game.top - h)/2, w, h, px);
                        if !shown {
                            unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
                            shown = true;
                        }
                    }
                    drawn = generation;
                } else { last_page = None; }
                std::thread::sleep(Duration::from_millis(pause));
                continue;
            }
            desk_at = [0; 4];
            let mut panel = WANT.lock().unwrap_or_else(|e| e.into_inner()).clone();
            if matches!(panel, Some(Content::Alert(..))) && crate::settings::shop::weather::alert().is_none() {
                // Its time is over: whatever else there is to show.
                crate::settings::menu::hint();
                panel = WANT.lock().unwrap_or_else(|e| e.into_inner()).clone();
            }
            match panel {
                None => {
                    if shown {
                        // SAFETY: our window.
                        unsafe { ShowWindow(hwnd, SW_HIDE) };
                        shown = false;
                    }
                    last = None;
                }
                Some(p) => {
                    let game = game_rect(hwnd);
                    // One line alone: in the look of the game's own prompts.
                    let line = match &p {
                        Content::Panel(panel) if panel.rows.len() == 1 && panel.rows[0].spans.len() == 1 => Some(panel.rows[0].spans[0].text.as_str()),
                        _ => None,
                    };
                    let high = game.as_ref().map_or(1080, |g| g.bottom - g.top);
                    let alert = matches!(p, Content::Alert(..));
                    let resized = (line.is_some() || alert) && high != lines_for;
                    lines_for = high;
                    if changed || filling && line.is_some() || generation != drawn || last.is_none() || resized {
                        let r = match &p {
                            Content::Alert(title, line) => larp_gpu::phonescreen::alert(title, line, high),
                            Content::Panel(_) if line.is_some() => larp_gpu::phonescreen::pill(line.unwrap_or_default(), high, held as f32 / 20.0),
                            Content::Panel(panel) => render(panel),
                        };
                        if let Some(folder) = &dump {
                            dumped += 1;
                            dump_bmp(folder, dumped, r.0, r.1, &r.2);
                            match &p {
                                Content::Alert(title, line) => tracing::info!("overlay: alert {dumped}: {title} | {line}"),
                                Content::Panel(panel) => tracing::info!("overlay: panel {dumped}: {}", text_of(panel)),
                            }
                        }
                        last = Some(r);
                    }
                    if let (Some((w, h, px)), Some(game)) = (&last, game) {
                        let (x, y) = if alert {
                            ((game.right - w - high / 22).max(game.left), game.top + high / 11)
                        } else if line.is_some() {
                            // Bottom right, where the game keeps its button hints.
                            let margin = high / 22;
                            ((game.right - w - margin).max(game.left), (game.bottom - h - margin).max(game.top))
                        } else {
                            (game.left + 32, game.top + 32)
                        };
                        present(hwnd, x, y, *w, *h, px);
                        if !shown {
                            // SAFETY: our window.
                            unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
                            shown = true;
                        }
                    }
                }
            }
            drawn = generation;
        }
        std::thread::sleep(Duration::from_millis(30));
    }
}

/// The computer's picture (1920 x 1080) at another size, smoothly.
fn fitted(rgba: &[[u8; 4]], w: i32, h: i32) -> Vec<u32> {
    let (fw, fh) = larp_gpu::phonescreen::WIDE;
    let (fw, fh) = (fw as usize, fh as usize);
    let opaque = |p: [u8; 4]| u32::from_le_bytes([p[2], p[1], p[0], 255]);
    if (w as usize, h as usize) == (fw, fh) {
        return rgba.iter().map(|&p| opaque(p)).collect();
    }
    // Between which two, and how far to the second (0..256).
    let between = |n: i32, from: usize| -> Vec<(usize, usize, u32)> {
        (0..n).map(|i| {
            let t = ((i as f32 + 0.5) * from as f32 / n as f32 - 0.5).clamp(0.0, from as f32 - 1.0);
            (t as usize, (t as usize + 1).min(from - 1), (t.fract() * 256.0) as u32)
        }).collect()
    };
    let (across, down) = (between(w, fw), between(h, fh));
    let mut out = Vec::with_capacity((w * h) as usize);
    for &(y0, y1, fy) in &down {
        let (a, b) = (&rgba[y0 * fw..(y0 + 1) * fw], &rgba[y1 * fw..(y1 + 1) * fw]);
        for &(x0, x1, fx) in &across {
            let mix = |k: usize| {
                let top = u32::from(a[x0][k]) * (256 - fx) + u32::from(a[x1][k]) * fx;
                let foot = u32::from(b[x0][k]) * (256 - fx) + u32::from(b[x1][k]) * fx;
                ((top * (256 - fy) + foot * fy) >> 16) as u8
            };
            out.push(opaque([mix(0), mix(1), mix(2), 255]));
        }
    }
    out
}

pub(super) fn present(hwnd: HWND, x: i32, y: i32, w: i32, h: i32, px: &[u32]) {
    present_faded(hwnd, x, y, w, h, px, 255);
}

/// The same, as strong as `strength` says.
pub(super) fn present_faded(hwnd: HWND, x: i32, y: i32, w: i32, h: i32, px: &[u32], strength: u8) {
    // SAFETY: GDI objects of our own, freed here; the window is ours.
    unsafe {
        let screen = GetDC(std::ptr::null_mut());
        let dc = CreateCompatibleDC(screen);
        let mut info: BITMAPINFO = std::mem::zeroed();
        info.bmiHeader = BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            ..std::mem::zeroed()
        };
        let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
        let dib = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, std::ptr::null_mut(), 0);
        if !dib.is_null() && !bits.is_null() {
            std::ptr::copy_nonoverlapping(px.as_ptr(), bits as *mut u32, px.len());
            let old = SelectObject(dc, dib);
            let at = POINT { x, y };
            let size = SIZE { cx: w, cy: h };
            let from = POINT { x: 0, y: 0 };
            let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: strength, AlphaFormat: AC_SRC_ALPHA as u8 };
            UpdateLayeredWindow(hwnd, screen, &at, &size, dc, &from, 0, &blend, ULW_ALPHA);
            SelectObject(dc, old);
            DeleteObject(dib);
        }
        DeleteDC(dc);
        ReleaseDC(std::ptr::null_mut(), screen);
    }
}
