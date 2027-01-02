//! The start: the log, the settings, VC Network, the title, the hooks.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

pub(crate) const VERSION: &str = "1.0.0";
pub(crate) const BUILD: &str = "dev13";

/// The hooks go in this long after the title is there: other mods place theirs at
/// 12, 20 and 28 seconds, and VC Network at once.
const HOOKS_AFTER: Duration = Duration::from_secs(16);

#[cfg(windows)]
pub(crate) fn attach(module: usize) {
    use windows_sys::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError};
    let name: Vec<u16> = format!("Local\\leonidalaw-{}", std::process::id()).encode_utf16().chain(Some(0)).collect();
    // SAFETY: a named mutex of our own, kept for the process's life: one copy only.
    let first = unsafe {
        let m = windows_sys::Win32::System::Threading::CreateMutexW(std::ptr::null(), 0, name.as_ptr());
        !m.is_null() && GetLastError() != ERROR_ALREADY_EXISTS
    };
    if !first {
        return;
    }
    let _ = std::thread::Builder::new().name("leonidalaw".into()).spawn(move || {
        let dir = larp_hle::runtime::image_path(module).and_then(|p| p.parent().map(Path::to_path_buf)).unwrap_or_else(|| PathBuf::from("."));
        run(&dir);
    });
}

/// Where its log goes, and what it keeps.
pub(crate) static HOME: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();

#[cfg(windows)]
fn init_log(dir: &Path) {
    let home = HOME.get_or_init(|| std::env::var_os("LARP_DATA_DIR").map_or_else(|| dir.to_path_buf(), PathBuf::from));
    if let Ok(file) = std::fs::File::create(home.join("LeonidaLaw.log")) {
        let _ = tracing_subscriber::fmt().with_writer(std::sync::Mutex::new(file)).with_ansi(false).with_target(false).try_init();
    }
}

#[cfg(windows)]
fn run(dir: &Path) {
    use crate::link::Found;
    init_log(dir);
    tracing::info!("Leonida Law {VERSION}, build {BUILD}: loaded");
    crate::shopconfig::init(dir);
    let started = Instant::now();
    let base = loop {
        if let Some(b) = larp_hle::title::find() {
            break b;
        }
        if started.elapsed() > Duration::from_secs(600) {
            tracing::warn!("off: the game did not appear in 10 minutes");
            return;
        }
        std::thread::sleep(Duration::from_millis(100));
    };
    let there = Instant::now();
    if let Err(e) = crate::modaddr::init(base, larp_hle::runtime::image_path(base).as_deref(), true) {
        tracing::warn!("off: {e}");
        return;
    }
    // (At once, as VC Network does: its work starts with the hooks.)
    let scripted = crate::vicehook::install();
    std::thread::sleep(HOOKS_AFTER.saturating_sub(there.elapsed()));
    match crate::link::find() {
        Found::Alone => tracing::info!("by itself: no VC Network here"),
        Found::Linked => tracing::info!("with VC Network: it takes the fines, the tickets and the drugs, and its bribes count"),
        Found::Other => {
            tracing::warn!("off: this VC Network has police of its own. Get the newest VC Network, or take one of the two out.");
            return;
        }
    }
    if crate::host::install(base, scripted) {
        tracing::info!("on after {} ms; {}", started.elapsed().as_millis(), crate::modaddr::summary());
    }
}
