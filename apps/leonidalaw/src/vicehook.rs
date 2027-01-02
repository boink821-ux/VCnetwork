//! ViceHook by itself (not VISE's stand-in of that name): the work runs as one
//! of its scripts, as VC Network's does.

use std::sync::OnceLock;
use windows_sys::Win32::Foundation::HMODULE;
use windows_sys::Win32::System::LibraryLoader::{GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, GET_MODULE_HANDLE_EX_FLAG_PIN, GetModuleFileNameW, GetModuleHandleExW, GetModuleHandleW, GetProcAddress};
use windows_sys::Win32::System::ProcessStatus::EnumProcessModules;
use windows_sys::Win32::System::Threading::GetCurrentProcess;
use windows_sys::core::{s, w};

type Register = unsafe extern "C" fn(HMODULE, extern "C" fn());
type Wait = unsafe extern "C" fn(u32);
type Init = unsafe extern "C" fn(u64);
type Call = unsafe extern "C" fn() -> *const u64;

struct Api {
    wait: Wait,
    init: Init,
    call: Call,
}

static API: OnceLock<Api> = OnceLock::new();

/// PLAYER_PED_ID.
const PLAYER: u64 = 0x6471_f11f_f69d_8a77;

extern "C" fn script() {
    let Some(api) = API.get() else { return };
    tracing::info!("ViceHook runs the script");
    loop {
        // SAFETY: on the script's own thread, as its host says.
        let me = unsafe {
            (api.init)(PLAYER);
            let r = (api.call)();
            if r.is_null() { [0; 2] } else { [*r, *r.add(1)] }
        };
        crate::host::work(me);
        // SAFETY: as above; once a frame.
        unsafe { (api.wait)(0) };
    }
}

/// ViceHook itself: VISE's stand-in may be there under the same name too.
unsafe fn standalone() -> Option<HMODULE> {
    // SAFETY: our own process; the buffers are ours.
    unsafe {
        if GetModuleHandleW(w!("ViceHook.dll")).is_null() {
            return None;
        }
        let mut modules = vec![std::ptr::null_mut(); 2048];
        let mut needed = 0u32;
        if EnumProcessModules(GetCurrentProcess(), modules.as_mut_ptr(), (modules.len() * 8) as u32, &mut needed) == 0 {
            return None;
        }
        modules.truncate(needed as usize / 8);
        modules.into_iter().find(|&m| {
            let mut name = vec![0u16; 32_768];
            let n = GetModuleFileNameW(m, name.as_mut_ptr(), name.len() as u32) as usize;
            String::from_utf16_lossy(&name[..n]).rsplit(['\\', '/']).next().is_some_and(|f| f.eq_ignore_ascii_case("ViceHook.dll")) && GetProcAddress(m, s!("vise_compat_vicehook_init")).is_none()
        })
    }
}

/// True: registered with it.
pub(crate) fn install() -> bool {
    // SAFETY: names of a module and its exports; ours is pinned first.
    unsafe {
        let Some(host) = standalone() else { return false };
        let find = || Some((GetProcAddress(host, s!("scriptRegister"))?, GetProcAddress(host, s!("scriptWait"))?, GetProcAddress(host, s!("nativeInit"))?, GetProcAddress(host, s!("nativeCall"))?));
        let Some((register, wait, init, call)) = find() else { return false };
        let mut us = std::ptr::null_mut();
        if GetModuleHandleExW(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_PIN, script as *const () as *const u16, &mut us) == 0 {
            return false;
        }
        let api = Api { wait: std::mem::transmute::<_, Wait>(wait), init: std::mem::transmute::<_, Init>(init), call: std::mem::transmute::<_, Call>(call) };
        if API.set(api).is_err() {
            return false;
        }
        std::mem::transmute::<_, Register>(register)(us, script);
    }
    tracing::info!("the work runs as a script of ViceHook");
    true
}
