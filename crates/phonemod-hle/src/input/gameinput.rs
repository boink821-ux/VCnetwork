//! The title's GameInput, wrapped (see the parent module).

use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use windows_sys::Win32::System::LibraryLoader::{
    GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
    GetModuleHandleExW, GetModuleHandleW,
};
use windows_sys::Win32::System::Memory::{PAGE_READWRITE, VirtualProtect};

use super::{GamepadState, give, note_walk};
use crate::settings::menu;
use crate::title;

#[path = "native_import.rs"]
mod native_import;

const CURRENT: usize = 4;
const NEXT: usize = 5;
const PREVIOUS: usize = 6;
const TIMESTAMP: usize = 5;
const KEY_COUNT: usize = 14;
const KEY_STATE: usize = 15;
const GAMEPAD_STATE: usize = 22;

static ORIGINAL_CURRENT: AtomicUsize = AtomicUsize::new(0);
static ORIGINAL_NEXT: AtomicUsize = AtomicUsize::new(0);
static ORIGINAL_PREVIOUS: AtomicUsize = AtomicUsize::new(0);
static ORIGINAL_STATE: AtomicUsize = AtomicUsize::new(0);
static ORIGINAL_COUNT: AtomicUsize = AtomicUsize::new(0);
static ORIGINAL_KEYS: AtomicUsize = AtomicUsize::new(0);
static READING_WRAPPED: AtomicBool = AtomicBool::new(false);
type Current = unsafe extern "system" fn(*mut c_void, u32, *mut c_void, *mut *mut c_void) -> i32;
type Other = unsafe extern "system" fn(*mut c_void, *mut c_void, u32, *mut c_void, *mut *mut c_void) -> i32;
type Timestamp = unsafe extern "system" fn(*mut c_void) -> u64;
type Count = unsafe extern "system" fn(*mut c_void) -> u32;
type Keys = unsafe extern "system" fn(*mut c_void, u32, *mut c_void) -> u32;
type State = unsafe extern "system" fn(*mut c_void, *mut GamepadState) -> bool;
type Create = unsafe extern "system" fn(*mut *mut c_void) -> i32;

// Tequila Native polls its GameInput shim from the frame thread only when
// the title's GameInputCreate import points to an external factory. Merely
// wrapping the shim's vtable as below is not sufficient on that renderer.
static ORIGINAL_FACTORY: AtomicUsize = AtomicUsize::new(0);

fn is_tequila_native_module(name: &str) -> bool {
    name.eq_ignore_ascii_case("tequila_native.dll") || name.eq_ignore_ascii_case("tequila-native.exe")
}

/// Restrict this bridge to Tequila's own factory, not other ports or a
/// factory already installed by another input mod. Native 0.8.1 puts the
/// shim in tequila_native.dll (native/apps/game/Cargo.toml).
fn is_tequila_native_factory(factory: usize) -> bool {
    let mut module = std::ptr::null_mut();
    // SAFETY: FROM_ADDRESS treats the second argument as an address, not a string.
    let found = unsafe {
        GetModuleHandleExW(
            GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
            factory as _,
            &mut module,
        )
    };
    found != 0 && crate::runtime::image_path(module as usize)
        .and_then(|path| path.file_name().map(|name| name.to_string_lossy().into_owned()))
        .is_some_and(|name| is_tequila_native_module(&name))
}

unsafe extern "system" fn native_factory(out: *mut *mut c_void) -> i32 {
    let original = ORIGINAL_FACTORY.load(Ordering::Acquire);
    if original == 0 || original == native_factory as *const () as usize {
        return 0x80004005_u32 as i32; // E_FAIL
    }
    // SAFETY: the stored factory is the original GameInputCreate, with this ABI.
    // The existing vtable wrappers handle input and release; no extra refcount.
    unsafe { std::mem::transmute::<usize, Create>(original)(out) }
}

fn replace_factory(slot: &AtomicUsize, original: usize, replacement: usize) -> bool {
    slot.compare_exchange(original, replacement, Ordering::AcqRel, Ordering::Acquire).is_ok()
}

fn native_bridge(slot: usize, original: usize) {
    if !is_tequila_native_factory(original) || slot % std::mem::align_of::<AtomicUsize>() != 0 {
        return;
    }
    // The caller has already resolved and used this import slot. Leave it
    // writable, like title::swap_slot, since other mods may chain it too.
    let mut old = 0;
    // SAFETY: slot is the aligned, process-lifetime GameInputCreate import.
    if unsafe { VirtualProtect(slot as *const _, size_of::<usize>(), PAGE_READWRITE, &mut old) } == 0 {
        tracing::warn!("input: Tequila Native GameInput factory slot is not writable");
        return;
    }
    ORIGINAL_FACTORY.store(original, Ordering::Release);
    // SAFETY: the aligned writable import slot is a pointer-sized value. Do
    // not replace a factory that changed while our vtable wrappers installed.
    let slot = unsafe { &*(slot as *const AtomicUsize) };
    if replace_factory(slot, original, native_factory as *const () as usize) {
        tracing::info!("input: Tequila Native external GameInput bridge enabled");
    } else {
        tracing::info!("input: GameInput factory changed; leaving the other input hook in place");
    }
}

#[test]
fn native_bridge_targets_only_tequila_native_modules() {
    assert!(is_tequila_native_module("tequila_native.dll"));
    assert!(is_tequila_native_module("TEQUILA-NATIVE.EXE"));
    assert!(!is_tequila_native_module("tequila.exe"));
    assert!(!is_tequila_native_module("vodka.exe"));
    assert!(!is_tequila_native_module("truekeys.dll"));
}

#[test]
fn native_bridge_does_not_replace_a_changed_factory() {
    let slot = AtomicUsize::new(1);
    assert!(replace_factory(&slot, 1, 3));
    assert_eq!(slot.load(Ordering::Acquire), 3);
    assert!(!replace_factory(&slot, 1, 4));
    assert_eq!(slot.load(Ordering::Acquire), 3);
}

/// Wraps the title's input once the loader has bound its GameInput import.
pub fn install(title_base: usize) -> Result<(), String> {
    super::engine::watch(title_base);
    if let Some(slot) = title::import_slot_or(title_base, "gameinput.dll", "GameInputCreate", Some(1)) {
        return wrap(title_base, slot);
    }
    // Tequila Native hides GameInput from Windows' rewritten PE imports.
    // Require its native library and the process title; never apply this
    // fallback on Vodka/the classic port or an unknown native image.
    let native = unsafe {
        !GetModuleHandleW(windows_sys::core::w!("tequila_native.dll")).is_null()
            && GetModuleHandleW(std::ptr::null()) as usize == title_base
    };
    if native {
        let rva = native_import::gameinput_slot_rva(|rva, out| {
            let Some(at) = title_base.checked_add(rva as usize) else { return false };
            if at.checked_add(out.len()).is_none() || !title::readable(at, out.len()) { return false }
            // SAFETY: this is the mapped title and the checked range is readable.
            unsafe { std::ptr::copy_nonoverlapping(at as *const u8, out.as_mut_ptr(), out.len()) };
            true
        }).ok_or("Tequila Native's original GameInput import metadata is missing, malformed, or unsupported")?;
        let slot = title_base.checked_add(rva as usize).ok_or("Tequila Native GameInput slot address overflow")?;
        tracing::info!("input: Tequila Native original GameInput import found in the kept PE table");
        return wrap(title_base, slot);
    }
    let (dll, slot) = title::import_slot_any(title_base, "GameInputCreate").ok_or("the title imports no GameInputCreate")?;
    tracing::info!("input: GameInputCreate comes from the port's {dll}");
    // (That one answers only once the port has started its own part.)
    std::thread::spawn(move || {
        let mut last = String::new();
        for _ in 0..600 {
            match wrap(title_base, slot) {
                Ok(()) => return,
                Err(e) => last = e,
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        tracing::warn!("input: {last}; the shop page cannot be opened from the pad");
    });
    Ok(())
}

fn wrap(title_base: usize, slot: usize) -> Result<(), String> {
    let original = title::bound(title_base, slot, 600).ok_or("GameInputCreate was not bound within 10 minutes")?;
    // SAFETY: the loader's GameInputCreate, as the title calls it.
    let create: Create = unsafe { std::mem::transmute(original) };
    let mut input: *mut c_void = std::ptr::null_mut();
    // SAFETY: as above; `input` receives the object.
    let hr = unsafe { create(&mut input) };
    if hr < 0 || input.is_null() {
        return Err(format!("GameInputCreate failed ({:#010x})", hr as u32));
    }
    // SAFETY: a COM-style object: its first word is its method table.
    let table = unsafe { *(input as *const *mut usize) };
    // SAFETY: slots 4..6 of IGameInput take these signatures.
    unsafe {
        let was = title::swap_slot(table.add(CURRENT) as usize, current as *const () as usize).ok_or("the input object's table is not writable")?;
        ORIGINAL_CURRENT.store(was, Ordering::Release);
        if let Some(was) = title::swap_slot(table.add(NEXT) as usize, next as *const () as usize) {
            ORIGINAL_NEXT.store(was, Ordering::Release);
        }
        if let Some(was) = title::swap_slot(table.add(PREVIOUS) as usize, previous as *const () as usize) {
            ORIGINAL_PREVIOUS.store(was, Ordering::Release);
        }
        let release: unsafe extern "system" fn(*mut c_void) -> u32 = std::mem::transmute(*table.add(2));
        release(input);
    }
    native_bridge(slot, original);
    tracing::info!("input: the title's GameInput is wrapped (object {input:p}): the pad reaches the shop menu first");
    Ok(())
}

/// The first reading's method table gets the gamepad wrapper (one table
/// serves every reading).
fn reading(out: *mut *mut c_void) {
    if READING_WRAPPED.load(Ordering::Acquire) || out.is_null() {
        return;
    }
    // SAFETY: the loader wrote a reading object (or null) there.
    let r = unsafe { *out };
    if r.is_null() || READING_WRAPPED.swap(true, Ordering::AcqRel) {
        return;
    }
    // SAFETY: IGameInputReading methods, matching the loader's READING table.
    unsafe {
        let table = *(r as *const *mut usize);
        match title::swap_slot(table.add(GAMEPAD_STATE) as usize, gamepad_state as *const () as usize) {
            Some(was) => {
                ORIGINAL_STATE.store(was, Ordering::Release);
                tracing::info!("input: the readings' gamepad state is wrapped");
                // Publish the forwarding addresses before other readers can
                // observe our wrappers. These two methods share one policy.
                let count = table.add(KEY_COUNT);
                let keys = table.add(KEY_STATE);
                ORIGINAL_COUNT.store(*count, Ordering::Release);
                ORIGINAL_KEYS.store(*keys, Ordering::Release);
                if title::swap_slot(count as usize, key_count as *const () as usize).is_none() {
                    tracing::warn!("input: phone keyboard isolation unavailable");
                } else if title::swap_slot(keys as usize, key_state as *const () as usize).is_none() {
                    let _ = title::swap_slot(count as usize, ORIGINAL_COUNT.load(Ordering::Acquire));
                    tracing::warn!("input: phone keyboard isolation unavailable");
                } else {
                    tracing::info!("input: mapped keys stay with the active phone shop");
                }
            }
            None => tracing::warn!("input: the reading's table is not writable; the pad does not reach the shop"),
        }
    }
}

fn keyboard_read(captured: bool, native: impl FnOnce() -> u32) -> u32 {
    if captured { 0 } else { native() }
}

unsafe extern "system" fn key_count(this: *mut c_void) -> u32 {
    // SAFETY: original GetKeyCount with its unmodified reading.
    keyboard_read(menu::phone_owns_keys(), || unsafe {
        std::mem::transmute::<usize, Count>(ORIGINAL_COUNT.load(Ordering::Acquire))(this)
    })
}

unsafe extern "system" fn key_state(this: *mut c_void, count: u32, out: *mut c_void) -> u32 {
    // SAFETY: forward GetKeyState with the caller's original buffer.
    keyboard_read(menu::phone_owns_keys(), || unsafe {
        std::mem::transmute::<usize, Keys>(ORIGINAL_KEYS.load(Ordering::Acquire))(this, count, out)
    })
}

unsafe extern "system" fn current(this: *mut c_void, kind: u32, device: *mut c_void, out: *mut *mut c_void) -> i32 {
    // SAFETY: the method we replaced, with its own arguments.
    let hr = unsafe { std::mem::transmute::<usize, Current>(ORIGINAL_CURRENT.load(Ordering::Acquire))(this, kind, device, out) };
    if hr >= 0 {
        reading(out);
    }
    hr
}

unsafe extern "system" fn next(this: *mut c_void, from: *mut c_void, kind: u32, device: *mut c_void, out: *mut *mut c_void) -> i32 {
    // SAFETY: as above.
    let hr = unsafe { std::mem::transmute::<usize, Other>(ORIGINAL_NEXT.load(Ordering::Acquire))(this, from, kind, device, out) };
    if hr >= 0 {
        reading(out);
    }
    hr
}

unsafe extern "system" fn previous(this: *mut c_void, from: *mut c_void, kind: u32, device: *mut c_void, out: *mut *mut c_void) -> i32 {
    // SAFETY: as above.
    let hr = unsafe { std::mem::transmute::<usize, Other>(ORIGINAL_PREVIOUS.load(Ordering::Acquire))(this, from, kind, device, out) };
    if hr >= 0 {
        reading(out);
    }
    hr
}

unsafe extern "system" fn gamepad_state(this: *mut c_void, state: *mut GamepadState) -> bool {
    super::engine::gameinput_read();
    // SAFETY: the method we replaced.
    let ok = unsafe { std::mem::transmute::<usize, State>(ORIGINAL_STATE.load(Ordering::Acquire))(this, state) };
    if !ok || state.is_null() {
        note_walk(None);
        return ok;
    }
    // SAFETY: successful GetGamepadState on this IGameInputReading.
    // Its timestamp stays the same when a held state is read again.
    let stamp = unsafe {
        let table = *(this as *const *const usize);
        std::mem::transmute::<usize, Timestamp>(*table.add(TIMESTAMP))(this)
    };
    // SAFETY: the loader filled the state.
    let _ = give(unsafe { &mut *state }, stamp, 0);
    ok
}

#[test]
fn keyboard_duplicate_is_never_sent_with_a_mapped_phone_press() {
    // GetKeyCount and GetKeyState return zero while captured. Other apps
    // receive the original result and untouched forwarding behaviour.
    let mut written = false;
    assert_eq!(keyboard_read(true, || 2), 0);
    assert_eq!(keyboard_read(true, || { written = true; 2 }), 0);
    assert!(!written);
    assert_eq!(keyboard_read(false, || 2), 2);
    assert_eq!(keyboard_read(false, || { written = true; 2 }), 2);
    assert!(written);
}
