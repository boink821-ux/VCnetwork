//! The mod in the game: finds PandaMart, puts the app on the phone, and
//! runs it on a thread of its own. The game is never made to wait.

use std::ffi::c_void;
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{HINSTANCE, HMODULE};
use windows_sys::Win32::System::LibraryLoader::{DisableThreadLibraryCalls, GetProcAddress};
use windows_sys::Win32::System::ProcessStatus::K32EnumProcessModules;
use windows_sys::Win32::System::SystemServices::DLL_PROCESS_ATTACH;
use windows_sys::Win32::System::Threading::GetCurrentProcess;

use crate::app::{App, House, Money, NAME};
use crate::draw::{Canvas, icon};
use crate::rng::Rng;

const VERSION: u32 = 2;
/// How long PandaMart may take to load.
const LOOK_FOR: Duration = Duration::from_secs(600);
/// A picture every so often while something moves.
const FRAME: Duration = Duration::from_millis(33);

/// As in PandaMart's guesthost.rs.
#[repr(C)]
#[derive(Default)]
struct State {
    open: u32,
    times_opened: u32,
    ready: u32,
    world: u32,
    cash: i64,
    chips: i64,
    busy: u32,
    ended: u32,
    result: u32,
    /// The day in the game.
    day: u32,
    bet: i64,
}

#[repr(C)]
struct Host {
    version: u32,
    size: u32,
    register: unsafe extern "C" fn(*const u8, usize, *const [u8; 4], u32) -> u32,
    state: unsafe extern "C" fn(*mut State),
    show: unsafe extern "C" fn(*const [u8; 4], usize) -> u32,
    press: extern "C" fn() -> u32,
    close: extern "C" fn(),
    buy: extern "C" fn(u32) -> u32,
    cash_out: extern "C" fn() -> u32,
    change: extern "C" fn(i64, u32) -> u32,
    log: unsafe extern "C" fn(*const u8, usize),
}

struct Mart(&'static Host);

impl House for Mart {
    fn buy(&mut self, dollars: u32) -> bool {
        (self.0.buy)(dollars) != 0
    }
    fn cash_out(&mut self) -> bool {
        (self.0.cash_out)() != 0
    }
    fn change(&mut self, by: i64, world: u32) -> bool {
        (self.0.change)(by, world) != 0
    }
    fn close(&mut self) {
        (self.0.close)();
    }
    fn log(&mut self, line: &str) {
        // SAFETY: the text lives through the call.
        unsafe { (self.0.log)(line.as_ptr(), line.len()) }
    }
}

impl Mart {
    fn state(&self) -> State {
        let mut s = State::default();
        // SAFETY: a State of our own, of the version asked for.
        unsafe { (self.0.state)(&mut s) };
        s
    }
}

/// PandaMart's table, from whichever loaded module exports it.
fn find() -> Option<&'static Host> {
    let mut all: [HMODULE; 1024] = [std::ptr::null_mut(); 1024];
    let mut bytes = 0u32;
    // SAFETY: the array's own size is given; modules are only asked by name.
    unsafe {
        if K32EnumProcessModules(GetCurrentProcess(), all.as_mut_ptr(), size_of_val(&all) as u32, &mut bytes) == 0 {
            return None;
        }
        let n = (bytes as usize / size_of::<HMODULE>()).min(all.len());
        let f = all[..n].iter().find_map(|&m| GetProcAddress(m, c"pandamart_app_host".as_ptr().cast()))?;
        let f: extern "C" fn(u32) -> *const Host = std::mem::transmute(f);
        f(VERSION).as_ref().filter(|h| h.version == VERSION && h.size as usize >= size_of::<Host>())
    }
}

/// Sound on or off is kept in casino.ini beside the DLL.
fn sound_file(module: usize) -> Option<std::path::PathBuf> {
    use windows_sys::Win32::System::LibraryLoader::GetModuleFileNameW;
    let mut name = [0u16; 1024];
    // SAFETY: our own module; the buffer's size is given.
    let n = unsafe { GetModuleFileNameW(module as HMODULE, name.as_mut_ptr(), name.len() as u32) } as usize;
    let dll = std::path::PathBuf::from(String::from_utf16(name.get(..n)?).ok()?);
    Some(dll.with_file_name("casino.ini"))
}

fn run(module: usize) {
    let started = Instant::now();
    let host = loop {
        if let Some(h) = find() {
            break h;
        }
        if started.elapsed() > LOOK_FOR {
            return;
        }
        std::thread::sleep(Duration::from_millis(500));
    };
    let mut mart = Mart(host);
    const SIDE: usize = 128;
    let icon = icon(SIDE, false);
    // SAFETY: the name and SIDE x SIDE pixels live through the call.
    if unsafe { (host.register)(NAME.as_ptr(), NAME.len(), icon.pixels().as_ptr(), SIDE as u32) } == 0 {
        mart.log("the casino is not on the phone: another app has the place");
        return;
    }
    let mut app = App::new(Rng::new());
    let file = sound_file(module);
    app.sound_on = file.as_ref().and_then(|f| std::fs::read_to_string(f).ok()).is_none_or(|t| !t.replace(' ', "").contains("sound=0"));
    let mut sound_kept = app.sound_on;
    let speaker = crate::sound::speaker::start();
    let mut canvas = Canvas::new();
    let (mut open, mut times) = (false, 0);
    loop {
        let s = mart.state();
        let now = Instant::now();
        // Closed, or closed and opened again between two looks.
        if open && (s.open == 0 || s.times_opened != times) {
            app.closed(&mut mart);
            open = false;
        }
        let money = Money { ready: s.ready != 0, world: s.world, cash: s.cash, chips: s.chips, busy: s.busy != 0, ended: s.ended, result: s.result, bet: s.bet, day: s.day };
        app.money(money, &mut mart, now);
        if s.open == 0 {
            std::thread::sleep(Duration::from_millis(60));
            continue;
        }
        if !open {
            (open, times) = (true, s.times_opened);
            app.opened();
        }
        loop {
            match (host.press)() {
                0 => break,
                act => app.press(act, &mut mart, now),
            }
        }
        let changed = app.step(now);
        for s in app.sounds.drain(..) {
            let _ = speaker.send(s);
        }
        if app.sound_on != sound_kept {
            sound_kept = app.sound_on;
            if let Some(f) = &file {
                let _ = std::fs::write(f, format!("# Casino: 1 with sound, 0 without.\r\nsound = {}\r\n", u8::from(sound_kept)));
            }
        }
        if changed {
            app.draw(&mut canvas, now);
            let picture = canvas.picture();
            // SAFETY: a whole picture, copied before the call returns.
            unsafe { (host.show)(picture.as_ptr(), picture.len()) };
        }
        std::thread::sleep(FRAME.saturating_sub(now.elapsed()).max(Duration::from_millis(4)));
    }
}

#[unsafe(no_mangle)]
extern "system" fn DllMain(module: HINSTANCE, reason: u32, _: *mut c_void) -> i32 {
    if reason == DLL_PROCESS_ATTACH {
        // SAFETY: our own module handle.
        unsafe { DisableThreadLibraryCalls(module) };
        let _ = std::thread::Builder::new().name("casino".into()).spawn({
            let module = module as usize;
            move || run(module)
        });
    }
    1
}
