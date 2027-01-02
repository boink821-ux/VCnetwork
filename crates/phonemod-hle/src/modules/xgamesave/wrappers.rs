//! The same seven calls under VIctory Bogdy. That port has no `QueryApiImpl`
//! of its own: once the mods are loaded it writes a jump (E9) over the first
//! bytes of the title's own XGameSave functions, which leads to its own. The
//! object `super::install` wraps elsewhere is then never asked.
//!
//! So the jumps are waited for, and a jump of ours goes over each: to the
//! method that watches the call, which passes it on to the port's as it came.

use std::ffi::{c_char, c_void};
use std::sync::atomic::{AtomicU16, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use super::{CREATE_CONTAINER, CREATE_UPDATE, IID_2026, ORIGINALS, READ_ASYNC, READ_BLOBS, READ_RESULT, SUBMIT_ASYNC, SUBMIT_RESULT};
use crate::title;

/// The title's functions in build 1794606036, the build that port replaces
/// them in by these same addresses. Each is looked at before it is touched.
const FUNCTIONS: [(usize, usize); 7] = [
    (CREATE_CONTAINER, 0x55d_f6c0),
    (READ_BLOBS, 0x55d_f864),
    (READ_ASYNC, 0x55d_f918),
    (READ_RESULT, 0x55d_f9bc),
    (CREATE_UPDATE, 0x55d_fa60),
    (SUBMIT_ASYNC, 0x55d_fc04),
    (SUBMIT_RESULT, 0x55d_fc84),
];
/// The shortest of them is longer than this.
const LEN: usize = 0x68;
/// Where in the function our long jump goes. Nothing comes there any more:
/// the port's jump is over the start.
const OURS: usize = 16;

/// The port's function for each slot.
static PORTS: [AtomicUsize; 30] = [const { AtomicUsize::new(0) }; 30];

fn port(slot: usize) -> usize {
    PORTS[slot].load(Ordering::Acquire)
}

type P = *mut c_void;

/// What stands for the wrapped object's method: the port's function, which
/// has no object. And what the title comes to: the watching method.
macro_rules! pair {
    ($slot:ident, $watch:ident, $to_port:ident, $from_title:ident, $($a:ident: $t:ty),+) => {
        unsafe extern "win64" fn $to_port(_: P, $($a: $t),+) -> i32 {
            // SAFETY: what the port's own jump led to, called as the title called it.
            unsafe { std::mem::transmute::<usize, unsafe extern "win64" fn($($t),+) -> i32>(port($slot))($($a),+) }
        }
        unsafe extern "win64" fn $from_title($($a: $t),+) -> i32 {
            // SAFETY: the title's own arguments; the object is only passed on.
            unsafe { super::$watch(std::ptr::null_mut(), $($a),+) }
        }
    };
}
pair!(CREATE_CONTAINER, create_container, port_create_container, title_create_container, provider: P, name: *const c_char, out: *mut P);
pair!(READ_BLOBS, read_blobs, port_read_blobs, title_read_blobs, container: P, names: *const *const c_char, count: *mut u32, size: usize, out: *mut u8);
pair!(READ_ASYNC, read_async, port_read_async, title_read_async, container: P, names: *const *const c_char, count: u32, block: P);
pair!(READ_RESULT, read_result, port_read_result, title_read_result, block: P, size: usize, out: *mut u8, count: *mut u32);
pair!(CREATE_UPDATE, create_update, port_create_update, title_create_update, container: P, display: *const c_char, out: *mut P);
pair!(SUBMIT_ASYNC, submit_async, port_submit_async, title_submit_async, update: P, block: P);
pair!(SUBMIT_RESULT, submit_result, port_submit_result, title_submit_result, block: P);

/// (to the port's, from the title)
fn pair(slot: usize) -> (usize, usize) {
    match slot {
        CREATE_CONTAINER => (port_create_container as *const () as usize, title_create_container as *const () as usize),
        READ_BLOBS => (port_read_blobs as *const () as usize, title_read_blobs as *const () as usize),
        READ_ASYNC => (port_read_async as *const () as usize, title_read_async as *const () as usize),
        READ_RESULT => (port_read_result as *const () as usize, title_read_result as *const () as usize),
        CREATE_UPDATE => (port_create_update as *const () as usize, title_create_update as *const () as usize),
        SUBMIT_ASYNC => (port_submit_async as *const () as usize, title_submit_async as *const () as usize),
        _ => (port_submit_result as *const () as usize, title_submit_result as *const () as usize),
    }
}

/// Whether the port is the one that replaces the title's functions.
pub fn port_is_here() -> bool {
    // SAFETY: a plain query by name.
    !unsafe { windows_sys::Win32::System::LibraryLoader::GetModuleHandleA(c"bogdy_native.dll".as_ptr().cast()) }.is_null()
}

fn bytes(at: usize) -> Option<[u8; LEN]> {
    // SAFETY: found readable just now.
    title::readable(at, LEN).then(|| unsafe { (at as *const [u8; LEN]).read_volatile() })
}

/// Is this the title's function that calls method `slot` of the game-save
/// interface? By what the port's jump leaves of it.
fn is_function(at: usize, b: &[u8; LEN], slot: usize) -> bool {
    // mov rax, [rax + slot * 8]
    let mut call = [0x48, 0x8b, 0x80, 0, 0, 0, 0];
    call[3..].copy_from_slice(&(slot as u32 * 8).to_le_bytes());
    // lea rdx, [the interface's id]
    let asks = (OURS..LEN - 7).filter(|&i| b[i..i + 3] == [0x48, 0x8d, 0x15]).any(|i| {
        let id = (at + i + 7).wrapping_add_signed(i32::from_le_bytes(b[i + 3..i + 7].try_into().unwrap()) as isize);
        // SAFETY: found readable just now.
        title::readable(id, 16) && unsafe { (id as *const [u8; 16]).read_unaligned() } == id_bytes()
    });
    // (The call is further on in the longest of them.)
    let body = at + OURS;
    asks && title::readable(body, 0x80 - OURS) && {
        // SAFETY: found readable just now.
        let rest = unsafe { std::slice::from_raw_parts(body as *const u8, 0x80 - OURS) };
        rest.windows(7).any(|w| w == call)
    }
}

/// The interface's id as it lies in memory.
fn id_bytes() -> [u8; 16] {
    let mut b = [0; 16];
    b[..4].copy_from_slice(&IID_2026.0.to_le_bytes());
    b[4..6].copy_from_slice(&IID_2026.1.to_le_bytes());
    b[6..8].copy_from_slice(&IID_2026.2.to_le_bytes());
    b[8..].copy_from_slice(&IID_2026.3);
    b
}

/// Where the port's jump at `at` leads, if it is there.
fn jump(at: usize, b: &[u8; LEN]) -> Option<usize> {
    (b[0] == 0xe9).then(|| (at + 5).wrapping_add_signed(i32::from_le_bytes(b[1..5].try_into().unwrap()) as isize))
}

/// Waits up to `most` for the port's jumps, then puts ours over them: all
/// seven or none.
pub fn watch(title_base: usize, most: Duration) -> Result<(), String> {
    let begun = Instant::now();
    let mut before: Option<[usize; 7]> = None;
    let to = loop {
        let mut now = [0; 7];
        for (i, (slot, rva)) in FUNCTIONS.into_iter().enumerate() {
            let at = title_base + rva;
            let b = bytes(at).ok_or("the title's save functions can't be read")?;
            if !is_function(at, &b, slot) {
                return Err(format!("the title's save function {slot} is not at {rva:#x}"));
            }
            now[i] = jump(at, &b).unwrap_or(0);
        }
        // Twice the same: none is half written.
        if !now.contains(&0) && before == Some(now) {
            break now;
        }
        before = Some(now);
        if begun.elapsed() > most {
            return Err("the port did not replace the title's save functions".into());
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    // All known before the first call can come through.
    for ((slot, _), to) in FUNCTIONS.into_iter().zip(to) {
        PORTS[slot].store(to, Ordering::Release);
        ORIGINALS[slot].store(pair(slot).0, Ordering::Release);
    }
    // The long jumps first, where nothing comes yet; then the starts.
    for (slot, rva) in FUNCTIONS {
        let mut code = [0xff, 0x25, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        code[6..].copy_from_slice(&(pair(slot).1 as u64).to_le_bytes());
        // SAFETY: inside the function checked above, behind the port's jump.
        write(title_base + rva + OURS, code.len(), |at| unsafe { std::ptr::copy_nonoverlapping(code.as_ptr(), at as *mut u8, code.len()) })?;
    }
    for (_, rva) in FUNCTIONS {
        // jmp short to OURS, in one write: a call sees the port's jump or ours.
        let short = u16::from_le_bytes([0xeb, (OURS - 2) as u8]);
        // SAFETY: the function's first two bytes, at an even address.
        write(title_base + rva, 2, |at| unsafe { (*(at as *const AtomicU16)).store(short, Ordering::Release) })?;
    }
    Ok(())
}

fn write(at: usize, len: usize, f: impl Fn(usize)) -> Result<(), String> {
    use windows_sys::Win32::System::Diagnostics::Debug::FlushInstructionCache;
    use windows_sys::Win32::System::Memory::{PAGE_EXECUTE_READWRITE, VirtualProtect};
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    let mut old = 0;
    // SAFETY: the title's own mapped code; its protection is put back.
    unsafe {
        if VirtualProtect(at as _, len, PAGE_EXECUTE_READWRITE, &mut old) == 0 {
            return Err("the title's save functions are not writable".into());
        }
        f(at);
        let mut was = 0;
        VirtualProtect(at as _, len, old, &mut was);
        FlushInstructionCache(GetCurrentProcess(), at as _, len);
    }
    Ok(())
}
