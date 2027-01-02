//! Detours and byte patches of the title's code for the mods-folder DLL
//! (apps\phonemod), under the names the mod's shared files call in larp
//! (`larp_loader::detour_found`, `larp_loader::patch`).
//!
//! In larp these run before any title code. A mods-folder DLL may install
//! them while the title runs, so every write is made with the process's
//! other threads suspended and none of them inside the bytes changed.
//! A function that starts with another mod's jump is chained: ours runs, then
//! theirs. Displaced instructions are copied as they are: any other function
//! whose first instructions branch or address relative to RIP is refused, as is one
//! with a branch back into the displaced bytes.
//!
//! On Linux the mod's host places them (linux.rs), before the title starts.

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub mod pengvin;
#[cfg(target_os = "linux")]
pub use linux::{call_site, call_stub, host, patch, stage_entry, win};

#[cfg(windows)]
use std::sync::Mutex;
use std::sync::atomic::AtomicUsize;
#[cfg(windows)]
use std::sync::atomic::Ordering;

use iced_x86::{Decoder, DecoderOptions, FlowControl, Instruction, OpKind};
#[cfg(windows)]
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE};
#[cfg(windows)]
use windows_sys::Win32::System::Diagnostics::Debug::{CONTEXT, CONTEXT_CONTROL_AMD64, FlushInstructionCache, GetThreadContext};
#[cfg(windows)]
use windows_sys::Win32::System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, TH32CS_SNAPTHREAD, THREADENTRY32, Thread32First, Thread32Next};
#[cfg(windows)]
use windows_sys::Win32::System::Memory::{MEM_COMMIT, MEM_RESERVE, PAGE_EXECUTE_READWRITE, VirtualAlloc, VirtualProtect};
#[cfg(windows)]
use windows_sys::Win32::System::Threading::{
    CreateMutexW, GetCurrentProcess, GetCurrentProcessId, ReleaseMutex, WaitForSingleObject, GetCurrentThreadId, OpenThread, ResumeThread, SuspendThread, THREAD_GET_CONTEXT,
    THREAD_SUSPEND_RESUME,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DetourError {
    /// The code at the address is not what a detour can move.
    OtherCode(usize),
    /// The bytes before a patch are not the ones expected.
    Mismatch(usize),
    /// No executable page within reach of a rel32.
    NoRoom(usize),
    Protect(usize),
    /// A thread stayed inside the bytes to change.
    Busy(usize),
    /// The mod's host did not place it (Linux).
    Refused(usize),
}

impl std::fmt::Display for DetourError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DetourError::OtherCode(a) => write!(f, "the code at {a:#x} cannot be moved (a branch, a RIP-relative operand, or a jump into it)"),
            DetourError::Mismatch(a) => write!(f, "the code at {a:#x} is not the code the patch was written for"),
            DetourError::NoRoom(a) => write!(f, "no free page near {a:#x}"),
            DetourError::Protect(a) => write!(f, "the code at {a:#x} cannot be made writable"),
            DetourError::Busy(a) => write!(f, "a thread stayed inside the code at {a:#x}"),
            DetourError::Refused(a) => write!(f, "the host did not place a detour at {a:#x}"),
        }
    }
}

impl std::error::Error for DetourError {}

/// Executable pages near the title, carved into stubs.
#[cfg(windows)]
struct Pages {
    /// (page start, bytes used)
    pages: Vec<(usize, usize)>,
}

#[cfg(windows)]
static PAGES: Mutex<Pages> = Mutex::new(Pages { pages: Vec::new() });
#[cfg(windows)]
const PAGE: usize = 0x1_0000;
#[cfg(windows)]
const STUB: usize = 64;

#[cfg(windows)]
fn near(a: usize, b: usize) -> bool {
    let d = a.abs_diff(b);
    d < 0x7000_0000
}

/// A stub of `STUB` bytes within rel32 reach of `target`.
#[cfg(windows)]
fn stub_near(target: usize) -> Result<usize, DetourError> {
    let mut pages = PAGES.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(p) = pages.pages.iter_mut().find(|(start, used)| near(*start, target) && used + STUB <= PAGE) {
        let at = p.0 + p.1;
        p.1 += STUB;
        return Ok(at);
    }
    let base = target & !(PAGE - 1);
    for step in 1..0x6000usize {
        for candidate in [base.wrapping_sub(step * PAGE), base.wrapping_add(step * PAGE)] {
            if candidate < 0x1_0000 || candidate >> 47 != 0 {
                continue;
            }
            // SAFETY: asks for fresh memory at a free address; fails if taken.
            let got = unsafe { VirtualAlloc(candidate as *const _, PAGE, MEM_COMMIT | MEM_RESERVE, PAGE_EXECUTE_READWRITE) } as usize;
            if got != 0 && near(got, target) {
                pages.pages.push((got, STUB));
                return Ok(got);
            }
        }
    }
    Err(DetourError::NoRoom(target))
}

/// Instructions from `at`, decoded from the bytes there.
///
/// # Safety
/// `len` bytes at `at` are readable.
unsafe fn decode(at: usize, len: usize) -> Vec<Instruction> {
    // SAFETY: by contract.
    let bytes = unsafe { std::slice::from_raw_parts(at as *const u8, len) };
    let mut d = Decoder::with_ip(64, bytes, at as u64, DecoderOptions::NONE);
    let mut out = Vec::new();
    while d.can_decode() {
        let i = d.decode();
        if i.is_invalid() {
            break;
        }
        out.push(i);
    }
    out
}

fn is_branch(i: &Instruction) -> bool {
    !matches!(i.flow_control(), FlowControl::Next)
}

fn near_target(i: &Instruction) -> Option<u64> {
    matches!(i.op0_kind(), OpKind::NearBranch16 | OpKind::NearBranch32 | OpKind::NearBranch64).then(|| i.near_branch_target())
}

/// How many bytes a detour of the function at `target` displaces: whole
/// instructions, none of them a branch or relative to RIP, and no branch
/// into them from the next 1 KB.
///
/// # Safety
/// As [`detour_found`].
unsafe fn displaced_len(target: usize, end: usize) -> Result<usize, DetourError> {
    // SAFETY: by contract the first bytes are code.
    let first = unsafe { decode(target, (end - target).clamp(16, 0x60)) };
    let mut len = 0usize;
    for i in &first {
        if len >= 5 {
            break;
        }
        if is_branch(i) || i.is_ip_rel_memory_operand() {
            return Err(DetourError::OtherCode(target));
        }
        len += i.len();
    }
    if len < 5 {
        return Err(DetourError::OtherCode(target));
    }
    // A branch from the rest of the function into the displaced bytes.
    // SAFETY: by contract.
    let body = unsafe { decode(target, 0x400) };
    if body.iter().filter_map(near_target).any(|t| t > target as u64 && t < (target + len) as u64) {
        return Err(DetourError::OtherCode(target));
    }
    Ok(len)
}

/// Where a function that starts with a jump goes: a detour someone placed
/// before us. LarpMoreBetter puts one on PLAYER_PED_ID before it loads mods
/// (apps/larp spawn_spot.rs), and refusing it kept the whole mod off there.
///
/// # Safety
/// As [`detour_found`].
#[cfg(any(windows, test))]
unsafe fn jumps_to(target: usize) -> Option<usize> {
    // SAFETY: by contract the first bytes are code.
    let b = unsafe { std::slice::from_raw_parts(target as *const u8, 6) };
    let to = match b {
        [0xe9, a, b, c, d, _] => (target + 5).wrapping_add_signed(i32::from_le_bytes([*a, *b, *c, *d]) as isize),
        [0xff, 0x25, a, b, c, d] => {
            let at = (target + 6).wrapping_add_signed(i32::from_le_bytes([*a, *b, *c, *d]) as isize);
            // SAFETY: the operand of a jump that runs whenever the function does.
            unsafe { (at as *const usize).read_unaligned() }
        }
        _ => return None,
    };
    (to >= 0x1_0000 && to >> 47 == 0).then_some(to)
}

/// Detours the function at `target` to `hook`; `original` gets a callable
/// copy of the function's start (the trampoline). `end` bounds the
/// instructions displaced (larp's meaning); a branch back into them from
/// the next 1 KB is looked for as well.
///
/// # Safety
/// `target` is the start of a function of the mapped title, readable for
/// 1 KB; `hook` has its signature.
#[cfg(windows)]
pub unsafe fn detour_found(target: usize, end: usize, hook: usize, original: &AtomicUsize) -> Result<(), DetourError> {
    // (From the first look at the code to the write.)
    let _turn = Turn::take();
    // Behind someone else's detour: ours goes first and calls theirs, which
    // calls the function. Only the jump's five bytes are written.
    // SAFETY: by contract.
    let theirs = unsafe { jumps_to(target) };
    let len = match theirs {
        Some(_) => 5,
        // SAFETY: by contract.
        None => unsafe { displaced_len(target, end) }?,
    };
    let stub = stub_near(target)?;
    // The stub: [jmp [rip+0]; hook] then the trampoline [displaced bytes; jmp [rip+0]; target+len].
    let mut code = [0xccu8; STUB];
    code[..6].copy_from_slice(&[0xff, 0x25, 0, 0, 0, 0]);
    code[6..14].copy_from_slice(&(hook as u64).to_le_bytes());
    let tramp = 16;
    // SAFETY: by contract `len` bytes at `target` are readable.
    let displaced = unsafe { std::slice::from_raw_parts(target as *const u8, len) };
    code[tramp..tramp + len].copy_from_slice(displaced);
    let back = tramp + len;
    code[back..back + 6].copy_from_slice(&[0xff, 0x25, 0, 0, 0, 0]);
    code[back + 6..back + 14].copy_from_slice(&((target + len) as u64).to_le_bytes());
    // SAFETY: the stub is ours, fresh, writable and executable.
    unsafe { std::ptr::copy_nonoverlapping(code.as_ptr(), stub as *mut u8, STUB) };
    original.store(theirs.unwrap_or(stub + tramp), Ordering::Release);
    let rel = (stub as i64 - (target as i64 + 5)) as i32;
    let mut jump = [0x90u8; 5];
    jump[0] = 0xe9;
    jump[1..5].copy_from_slice(&rel.to_le_bytes());
    // SAFETY: by contract `target` is title code; written with the other threads stopped.
    unsafe { write_stopped(target, &jump, None) }
}

/// As on Windows; the host writes the jump and keeps the trampoline.
///
/// # Safety
/// `target` is the start of a function of the mapped title, readable for
/// 1 KB; `hook` has its signature and the title's calling convention.
#[cfg(target_os = "linux")]
pub unsafe fn detour_found(target: usize, end: usize, hook: usize, original: &AtomicUsize) -> Result<(), DetourError> {
    if !win::readable(target, 0x400) {
        return Err(DetourError::OtherCode(target));
    }
    // SAFETY: by contract, and readable.
    let len = unsafe { displaced_len(target, end) }?;
    // SAFETY: as above.
    unsafe { linux::detour(target, len, hook, original) }
}

/// The game's script observer used by the VISE phone compatibility mode.
/// Accept only the existing adapter for that call. In particular an active
/// VISE native tracer must keep the call and leave this adapter uninstalled.
///
/// # Safety
/// The game build and call site have been checked by shoprooms. The
/// adapter matches that script ABI and lives for the entire game session.
#[cfg(windows)]
pub unsafe fn call_stub(target: usize, old: &[u8], stub: &[u8]) -> Result<(), DetourError> {
    if target == 0 || old != [0xc5, 0xf8, 0x77, 0x41, 0xff, 0xd7] || stub.len() != 27 {
        return Err(DetourError::OtherCode(target));
    }
    let adapter = stub_near(target)?;
    let distance = i32::try_from(adapter as i64 - (target as i64 + 5)).map_err(|_| DetourError::NoRoom(target))?;
    let mut call = [0x90; 6];
    call[0] = 0xe8;
    call[1..5].copy_from_slice(&distance.to_le_bytes());
    // SAFETY: an unused STUB-sized slot and the game's script call. Use
    // the DLL's normal checked patch, including the stopped-thread check.
    unsafe {
        std::ptr::copy_nonoverlapping(stub.as_ptr(), adapter as *mut u8, stub.len());
        FlushInstructionCache(GetCurrentProcess(), adapter as *const _, stub.len());
        patch(target, old, &call)
    }
}

/// `jmp [rip + 0]` and where to.
fn jump_to(hook: usize) -> [u8; 14] {
    let mut jump = [0xff, 0x25, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
    jump[6..].copy_from_slice(&(hook as u64).to_le_bytes());
    jump
}

/// Makes the direct call at `target` (the five bytes `old`) call `hook`, which has
/// the shape of the function it stands in for at this one place.
///
/// # Safety
/// `target` is a direct call in the mapped title; `hook` lives as long as it does.
#[cfg(windows)]
pub unsafe fn call_site(target: usize, old: &[u8; 5], hook: usize) -> Result<(), DetourError> {
    if target == 0 || old[0] != 0xe8 {
        return Err(DetourError::OtherCode(target));
    }
    let adapter = stub_near(target)?;
    let distance = i32::try_from(adapter as i64 - (target as i64 + 5)).map_err(|_| DetourError::NoRoom(target))?;
    let mut call = [0xe8; 5];
    call[1..].copy_from_slice(&distance.to_le_bytes());
    let jump = jump_to(hook);
    // SAFETY: an unused STUB-sized slot; the call is checked and changed by `patch`.
    unsafe {
        std::ptr::copy_nonoverlapping(jump.as_ptr(), adapter as *mut u8, jump.len());
        FlushInstructionCache(GetCurrentProcess(), adapter as *const _, jump.len());
        patch(target, old, &call)
    }
}

/// Replaces `old` at `target` with `new` (the same length or shorter).
///
/// # Safety
/// `target` is code of the mapped title and `new` is valid there.
#[cfg(windows)]
pub unsafe fn patch(target: usize, old: &[u8], new: &[u8]) -> Result<(), DetourError> {
    // SAFETY: by contract readable.
    let now = unsafe { std::slice::from_raw_parts(target as *const u8, old.len()) };
    if now != old || new.len() > old.len() {
        return Err(DetourError::Mismatch(target));
    }
    // SAFETY: by contract.
    unsafe { write_stopped(target, new, Some(old)) }
}

/// One of these mods at a time: two that stop each other's threads stop for good.
#[cfg(windows)]
struct Turn(HANDLE);

#[cfg(windows)]
impl Turn {
    fn take() -> Self {
        let name: Vec<u16> = format!("Local\\phonemod-patch-{}", std::process::id()).encode_utf16().chain(Some(0)).collect();
        // SAFETY: a named mutex of this process's mods; waited for 10 s at most.
        unsafe {
            let m = CreateMutexW(std::ptr::null(), 0, name.as_ptr());
            if !m.is_null() {
                WaitForSingleObject(m, 10_000);
            }
            Turn(m)
        }
    }
}

#[cfg(windows)]
impl Drop for Turn {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: our own handle.
            unsafe {
                ReleaseMutex(self.0);
                CloseHandle(self.0);
            }
        }
    }
}

/// Writes `bytes` at `at` with every other thread of the process suspended
/// and none of them executing inside the bytes. Allocates nothing while
/// threads are stopped (one of them may hold the heap's lock).
///
/// # Safety
/// `at` is code; the bytes are valid code there.
#[cfg(windows)]
unsafe fn write_stopped(at: usize, bytes: &[u8], expected: Option<&[u8]>) -> Result<(), DetourError> {
    let _turn = Turn::take();
    let ids = other_threads();
    let mut handles: Vec<HANDLE> = Vec::with_capacity(ids.len());
    for _ in 0..200 {
        handles.clear();
        let mut inside = false;
        for &id in &ids {
            // SAFETY: plain thread calls on a thread of our process.
            let h = unsafe { OpenThread(THREAD_SUSPEND_RESUME | THREAD_GET_CONTEXT, 0, id) };
            if h.is_null() {
                continue;
            }
            // SAFETY: as above.
            if unsafe { SuspendThread(h) } == u32::MAX {
                // SAFETY: our handle.
                unsafe { CloseHandle(h) };
                continue;
            }
            handles.push(h);
            let mut ctx: CONTEXT = unsafe { std::mem::zeroed() };
            ctx.ContextFlags = CONTEXT_CONTROL_AMD64;
            // SAFETY: a suspended thread of ours; `ctx` is aligned by its type.
            if unsafe { GetThreadContext(h, &mut ctx) } != 0 && (at..at + bytes.len()).contains(&(ctx.Rip as usize)) {
                inside = true;
            }
        }
        if !inside {
            // A second mod might have claimed this call during startup.
            // SAFETY: the mapped code was already checked by patch().
            if expected.is_some_and(|before| unsafe { std::slice::from_raw_parts(at as *const u8, before.len()) } != before) {
                resume(&handles);
                return Err(DetourError::Mismatch(at));
            }
            let mut old = 0u32;
            // SAFETY: the title's code page, made writable for the write only.
            let ok = unsafe { VirtualProtect(at as *const _, bytes.len(), PAGE_EXECUTE_READWRITE, &mut old) } != 0;
            if ok {
                // SAFETY: writable now; no thread runs here.
                unsafe {
                    std::ptr::copy_nonoverlapping(bytes.as_ptr(), at as *mut u8, bytes.len());
                    VirtualProtect(at as *const _, bytes.len(), old, &mut old);
                    FlushInstructionCache(GetCurrentProcess(), at as *const _, bytes.len());
                }
            }
            resume(&handles);
            return if ok { Ok(()) } else { Err(DetourError::Protect(at)) };
        }
        resume(&handles);
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    Err(DetourError::Busy(at))
}

#[cfg(windows)]
fn resume(handles: &[HANDLE]) {
    for &h in handles {
        // SAFETY: handles we opened and suspended.
        unsafe {
            ResumeThread(h);
            CloseHandle(h);
        }
    }
}

/// The ids of this process's threads other than the calling one.
#[cfg(windows)]
fn other_threads() -> Vec<u32> {
    let mut out = Vec::new();
    // SAFETY: a snapshot of the system's threads; read and closed here.
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0);
        if snap == INVALID_HANDLE_VALUE {
            return out;
        }
        let (pid, me) = (GetCurrentProcessId(), GetCurrentThreadId());
        let mut e: THREADENTRY32 = std::mem::zeroed();
        e.dwSize = std::mem::size_of::<THREADENTRY32>() as u32;
        let mut more = Thread32First(snap, &mut e) != 0;
        while more {
            if e.th32OwnerProcessID == pid && e.th32ThreadID != me {
                out.push(e.th32ThreadID);
            }
            more = Thread32Next(snap, &mut e) != 0;
        }
        CloseHandle(snap);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(windows)]
    #[inline(never)]
    extern "C" fn add(a: u64, b: u64) -> u64 {
        std::hint::black_box(a.wrapping_mul(3).wrapping_add(b))
    }

    #[cfg(windows)]
    static ORIGINAL: AtomicUsize = AtomicUsize::new(0);

    #[cfg(windows)]
    extern "C" fn hooked(a: u64, b: u64) -> u64 {
        let f: extern "C" fn(u64, u64) -> u64 = unsafe { std::mem::transmute(ORIGINAL.load(Ordering::Acquire)) };
        f(a, b) + 1000
    }

    #[test]
    fn decode_refuses_a_jump_first() {
        // jmp rel8; nop...
        let code = [0xeb, 0x10, 0x90, 0x90, 0x90, 0x90, 0x90, 0x90, 0x90, 0x90, 0x90, 0x90, 0x90, 0x90, 0x90, 0x90];
        let i = unsafe { decode(code.as_ptr() as usize, code.len()) };
        assert!(is_branch(&i[0]));
    }

    /// LarpMoreBetter's PLAYER_PED_ID as mods find it: its jump, then traps
    /// over the rest of the seven bytes it moved.
    #[test]
    fn a_detour_already_there_is_followed() {
        let mut code = [0x56u8, 0x57, 0x53, 0x48, 0x83, 0xec, 0x30, 0x83, 0x79, 0x10, 0x00, 0x48, 0x89, 0xce, 0x90, 0x90];
        let at = code.as_ptr() as usize;
        assert_eq!(unsafe { jumps_to(at) }, None);
        code[0] = 0xe9;
        code[1..5].copy_from_slice(&(-0x1000i32).to_le_bytes());
        code[5..7].fill(0xcc);
        assert_eq!(unsafe { jumps_to(at) }, Some(at + 5 - 0x1000));
        assert_eq!(unsafe { displaced_len(at, at + 0x10) }, Err(DetourError::OtherCode(at)));
        code[..6].copy_from_slice(&[0xff, 0x25, 0, 0, 0, 0]);
        code[6..14].copy_from_slice(&0x1_4450_4480u64.to_le_bytes());
        assert_eq!(unsafe { jumps_to(at) }, Some(0x1_4450_4480));
    }

    /// Three mods on one function, each placed on top of the last.
    #[cfg(windows)]
    #[test]
    fn detours_on_one_function_all_run() {
        static FIRST: AtomicUsize = AtomicUsize::new(0);
        static SECOND: AtomicUsize = AtomicUsize::new(0);
        extern "C" fn first(a: u64) -> u64 {
            let f: extern "C" fn(u64) -> u64 = unsafe { std::mem::transmute(FIRST.load(Ordering::Acquire)) };
            f(a) + 1000
        }
        extern "C" fn second(a: u64) -> u64 {
            let f: extern "C" fn(u64) -> u64 = unsafe { std::mem::transmute(SECOND.load(Ordering::Acquire)) };
            f(a) + 20_000
        }
        // push rsi; push rdi; push rbx; sub rsp, 0x30 (the native's own
        // start); mov rax, rcx; add rax, 7; add rsp, 0x30; pop x3; ret.
        const CODE: [u8; 22] = [
            0x56, 0x57, 0x53, 0x48, 0x83, 0xec, 0x30, 0x48, 0x89, 0xc8, 0x48, 0x83, 0xc0, 0x07, 0x48, 0x83, 0xc4, 0x30, 0x5b, 0x5f, 0x5e, 0xc3,
        ];
        // SAFETY: a page of our own, larger than the 1 KB that is decoded.
        unsafe {
            let at = VirtualAlloc(std::ptr::null(), PAGE, MEM_COMMIT | MEM_RESERVE, PAGE_EXECUTE_READWRITE) as usize;
            assert_ne!(at, 0);
            std::ptr::write_bytes(at as *mut u8, 0xcc, 0x1000);
            std::ptr::copy_nonoverlapping(CODE.as_ptr(), at as *mut u8, CODE.len());
            let f: extern "C" fn(u64) -> u64 = std::mem::transmute(at);
            assert_eq!(f(5), 12);
            detour_found(at, at + 0x30, first as *const () as usize, &FIRST).unwrap();
            // As larp's writer leaves the last moved instruction.
            std::ptr::write_bytes((at + 5) as *mut u8, 0xcc, 2);
            assert_eq!(f(5), 1012);
            detour_found(at, at + 0x30, second as *const () as usize, &SECOND).unwrap();
            assert_eq!(f(5), 21_012);
        }
    }

    #[cfg(windows)]
    #[test]
    fn a_function_is_detoured_and_its_start_still_runs() {
        let f = add as *const () as usize;
        assert_eq!(add(2, 3), 9);
        match unsafe { detour_found(f, f + 0x30, hooked as *const () as usize, &ORIGINAL) } {
            Ok(()) => assert_eq!(std::hint::black_box(add as extern "C" fn(u64, u64) -> u64)(2, 3), 1009),
            // A compiler may start this function with something we refuse;
            // the refusal itself is the behaviour under test then.
            Err(DetourError::OtherCode(_)) => {}
            Err(e) => panic!("{e}"),
        }
    }
}
