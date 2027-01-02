//! Loads and saves under VIctory Bogdy, without the game: its own copy of the
//! title in memory (BOGDY_EXE; skipped without it), the save functions
//! replaced as `bogdy_native.dll` replaces them (E9 to a stub nearby, INT3
//! behind it), and called as the title calls them.
#![cfg(windows)]

use std::ffi::{c_char, c_void};
use std::sync::Mutex;
use std::time::Duration;
use windows_sys::Win32::System::Memory::{MEM_COMMIT, MEM_RESERVE, PAGE_EXECUTE_READ, PAGE_EXECUTE_READWRITE, VirtualAlloc, VirtualProtect};

use phonemod_hle::modules::xgamesave::{self as saves, SaveSeen, wrappers};

type P = *mut c_void;
static CALLS: Mutex<Vec<String>> = Mutex::new(Vec::new());
static WRITES: Mutex<Vec<(String, u64)>> = Mutex::new(Vec::new());
fn say(s: String) { CALLS.lock().unwrap().push(s); }

unsafe extern "win64" fn create_container(provider: P, name: *const c_char, out: *mut P) -> i32 {
    say(format!("container {:?} {}", provider, unsafe { std::ffi::CStr::from_ptr(name) }.to_str().unwrap()));
    unsafe { *out = 0x100 as P };
    0
}
unsafe extern "win64" fn read_blobs(c: P, _: *const *const c_char, count: *mut u32, size: usize, out: *mut u8) -> i32 {
    say(format!("read {c:?} {size}"));
    unsafe { *count = 2; *out = 7 };
    0
}
unsafe extern "win64" fn read_async(c: P, _: *const *const c_char, count: u32, block: P) -> i32 { say(format!("read_async {c:?} {count} {block:?}")); 0 }
unsafe extern "win64" fn read_result(block: P, size: usize, out: *mut u8, count: *mut u32) -> i32 {
    say(format!("read_result {block:?} {size}"));
    unsafe { *count = 3; *out = 9 };
    0
}
unsafe extern "win64" fn create_update(c: P, _: *const c_char, out: *mut P) -> i32 { say(format!("update {c:?}")); unsafe { *out = 0x200 as P }; 0 }
unsafe extern "win64" fn submit_async(u: P, block: P) -> i32 { say(format!("submit {u:?} {block:?}")); 0 }
/// (Block 0x999 is one that fails.)
unsafe extern "win64" fn submit_result(block: P) -> i32 { say(format!("submitted {block:?}")); if block as usize == 0x999 { -5 } else { 0 } }

#[test]
fn loads_and_saves_are_seen_and_the_port_gets_every_call() {
    let Some(file) = std::env::var_os("BOGDY_EXE").map(|p| std::fs::read(p).unwrap()) else { return };
    let image = modsig::Image::from_file(&file).unwrap();
    let bytes = image.bytes();
    let base = unsafe { VirtualAlloc(std::ptr::null(), bytes.len() + 0x1000, MEM_COMMIT | MEM_RESERVE, PAGE_EXECUTE_READWRITE) } as usize;
    assert_ne!(base, 0);
    unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), base as *mut u8, bytes.len()) };

    // Not this port here: the DLL is not in the process.
    assert!(!wrappers::port_is_here());
    // Before the port has done its part nothing is touched.
    assert!(wrappers::watch(base, Duration::from_millis(120)).unwrap_err().contains("did not replace"));
    let code = unsafe { std::slice::from_raw_parts((base + 0x55d_f000) as *const u8, 0x1000) };
    assert_eq!(code, &bytes[0x55d_f000..0x55e_0000]);

    let functions: [(usize, usize, usize); 7] = [
        (0x55d_f6c0, create_container as *const () as usize, 8), (0x55d_f864, read_blobs as *const () as usize, 9),
        (0x55d_f918, read_async as *const () as usize, 9), (0x55d_f9bc, read_result as *const () as usize, 9),
        (0x55d_fa60, create_update as *const () as usize, 8), (0x55d_fc04, submit_async as *const () as usize, 8),
        (0x55d_fc84, submit_result as *const () as usize, 8),
    ];
    let place = move || for (i, (rva, to, len)) in functions.into_iter().enumerate() {
        let (at, stub) = (base + rva, base + bytes_end(base) + i * 16);
        unsafe {
            let mut s = [0x48u8, 0xb8, 0, 0, 0, 0, 0, 0, 0, 0, 0xff, 0xe0];
            s[2..10].copy_from_slice(&to.to_le_bytes());
            std::ptr::copy_nonoverlapping(s.as_ptr(), stub as *mut u8, 12);
            std::ptr::write_bytes((at + 5) as *mut u8, 0xcc, len - 5);
            ((at + 1) as *mut i32).write_unaligned((stub as i64 - at as i64 - 5) as i32);
            (at as *mut u8).write_volatile(0xe9);
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    fn bytes_end(base: usize) -> usize {
        let pe = base + unsafe { ((base + 0x3c) as *const u32).read() } as usize;
        (unsafe { ((pe + 24 + 56) as *const u32).read() } as usize + 0xfff) & !0xfff
    }
    let mut old = 0;
    assert_ne!(unsafe { VirtualProtect((base + 0x55d_f000) as _, 0x1000, PAGE_EXECUTE_READWRITE, &mut old) }, 0);
    // The port comes later than the mod, one function at a time.
    let late = std::thread::spawn(move || { std::thread::sleep(Duration::from_millis(200)); place(); });
    saves::on_write(|s: &SaveSeen| WRITES.lock().unwrap().push((s.name.clone(), s.version)));
    wrappers::watch(base, Duration::from_secs(10)).unwrap();
    late.join().unwrap();
    assert_ne!(unsafe { VirtualProtect((base + 0x55d_f000) as _, 0x1000, PAGE_EXECUTE_READ, &mut old) }, 0);

    unsafe {
        let f = |rva: usize| base + rva;
        let container: unsafe extern "win64" fn(P, *const c_char, *mut P) -> i32 = std::mem::transmute(f(0x55d_f6c0));
        let blobs: unsafe extern "win64" fn(P, *const *const c_char, *mut u32, usize, *mut u8) -> i32 = std::mem::transmute(f(0x55d_f864));
        let begin: unsafe extern "win64" fn(P, *const *const c_char, u32, P) -> i32 = std::mem::transmute(f(0x55d_f918));
        let result: unsafe extern "win64" fn(P, usize, *mut u8, *mut u32) -> i32 = std::mem::transmute(f(0x55d_f9bc));
        let update: unsafe extern "win64" fn(P, *const c_char, *mut P) -> i32 = std::mem::transmute(f(0x55d_fa60));
        let submit: unsafe extern "win64" fn(P, P) -> i32 = std::mem::transmute(f(0x55d_fc04));
        let submitted: unsafe extern "win64" fn(P) -> i32 = std::mem::transmute(f(0x55d_fc84));

        let (mut h, mut n, mut b) = (std::ptr::null_mut(), 0u32, 0u8);
        assert_eq!(container(0x5 as P, c"SARC0001".as_ptr(), &mut h), 0);
        assert_eq!(h as usize, 0x100);
        // A header is no load, a whole save is.
        assert_eq!(blobs(h, std::ptr::null(), &mut n, 296, &mut b), 0);
        assert_eq!((n, b, saves::last_load().0), (2, 7, 0));
        assert_eq!(blobs(h, std::ptr::null(), &mut n, 500_000, &mut b), 0);
        assert_eq!(saves::last_load().0, 1);
        assert_eq!(begin(h, std::ptr::null(), 2, 0x300 as P), 0);
        assert_eq!(result(0x300 as P, 510_000, &mut b, &mut n), 0);
        assert_eq!((n, b), (3, 9));
        let (loads, last) = saves::last_load();
        assert_eq!((loads, last.unwrap().name.as_str()), (2, "SARC0001"));
        assert!(saves::since_load().unwrap() < Duration::from_secs(5));

        let mut u = std::ptr::null_mut();
        for block in [0x400usize, 0x999, 0x401] {
            assert_eq!(update(h, c"x".as_ptr(), &mut u), 0);
            assert_eq!(submit(u, block as P), 0);
            assert_eq!(submitted(block as P), if block == 0x999 { -5 } else { 0 });
        }
    }
    // A failed save counts for nothing.
    assert_eq!(*WRITES.lock().unwrap(), [("SARC0001".to_owned(), 1), ("SARC0001".to_owned(), 2)]);
    let calls = CALLS.lock().unwrap();
    assert_eq!(calls[..5], ["container 0x5 SARC0001", "read 0x100 296", "read 0x100 500000", "read_async 0x100 2 0x300", "read_result 0x300 510000"]);
    assert_eq!(calls.len(), 5 + 9);
}
