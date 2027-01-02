//! The cell's own door, if it is one of the game's: looked for in the game's
//! list of doors, unlocked and driven open as the game's scripts do it (out of
//! VC Network's shopdoors.rs, where each step was found).

use crate::modaddr::Addr;
use crate::shop::call;
use crate::shoprooms::{entity_place, pool_from, read, read_u64, u32_at, u64_at};

const DOOR_TABLE: Addr = Addr(0x7c2_2880);
const OBJECT_POOL: Addr = Addr(0xabb_e2e8);
const DOOR_FLAGS: Addr = Addr(0x3cd_5ff0);
const LOCK_STATE: Addr = Addr(0x3cd_6e00);
const OPEN_RATIO: Addr = Addr(0x3cd_6e50);

#[derive(Clone, Copy, Debug)]
pub(crate) struct Door {
    id: u64,
    record: usize,
    handle: u32,
    pub(crate) at: [f32; 3],
}

/// Its lock, and how far it is open (0 to 1).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Stands {
    flags: u32,
    pub(crate) open: f32,
}

/// A half float, without its sign: they go both ways.
fn half(h: u16) -> f32 {
    let (e, m) = (i32::from(h >> 10 & 31), f32::from(h & 1023) / 1024.0);
    if e == 0 { m * 2f32.powi(-14) } else { (1.0 + m) * 2f32.powi(e - 15) }
}

impl Door {
    pub(crate) fn stands(&self) -> Option<Stands> {
        let b = read(self.record, 0x101)?;
        (u64_at(&b, 0x10) == self.id && u32_at(&b, 0x2c) == self.handle).then(|| Stands { flags: u32_at(&b, 0x34), open: half(u16::from_le_bytes([b[0xea], b[0xeb]])) })
    }
}

/// The doors within `r` m of `at`, the nearest first.
pub(crate) fn near(image: usize, at: [f32; 3], r: f32) -> Vec<Door> {
    let mut out = Vec::new();
    if image + DOOR_TABLE == 0 || image + OBJECT_POOL == 0 {
        return out;
    }
    let Some(head) = read(image + DOOR_TABLE, 16) else { return out };
    let groups = u32_at(&head, 0) as usize;
    let Some(table) = (1..=4096).contains(&groups).then(|| read(u64_at(&head, 8) as usize, groups * 0x110)).flatten() else { return out };
    let Some(pool) = read_u64(image + OBJECT_POOL).and_then(|o| pool_from(OBJECT_POOL.0, o as usize)) else { return out };
    for g in table.chunks_exact(0x110) {
        for i in (0..16).filter(|&i| g[i] & 0x80 == 0) {
            let (id, record) = (u64_at(g, 0x10 + i * 16), u64_at(g, 0x18 + i * 16) as usize);
            let Some(b) = read(record, 0x38) else { continue };
            let handle = u32_at(&b, 0x2c);
            if id == 0 || id != u64_at(&b, 0x10) || handle & 0x1_ffff == 0x1_ffff {
                continue;
            }
            let Some(p) = pool.entry(handle).map(|b| entity_place(&b)) else { continue };
            if (p[0] - at[0]).hypot(p[1] - at[1]) <= r && (p[2] - at[2]).abs() < 3.0 {
                out.push(Door { id, record, handle, at: p });
            }
        }
    }
    let far = |d: &Door| (d.at[0] - at[0]).hypot(d.at[1] - at[1]);
    out.sort_by(|a, b| far(a).total_cmp(&far(b)));
    out
}

/// Unlocks it and has it go open, or shut (its lock stays as it is then).
///
/// # Safety
/// On a script thread inside a native call.
pub(crate) unsafe fn drive(image: usize, d: &Door, open: bool) {
    let Some(s) = d.stands() else { return };
    if image + OPEN_RATIO == 0 || s.flags & 0x28_0000 == 0x08_0000 {
        // (Gone off its hinges.)
        return;
    }
    // SAFETY: by contract; a live door of the list, by its own id, and the
    // values VC Network and the game's scripts give.
    unsafe {
        if open && s.flags & 1 != 0 {
            if image + DOOR_FLAGS != 0 {
                call(image + DOOR_FLAGS, &[d.id, 1, 1, 0, 0]);
            }
            if d.stands().is_some_and(|s| s.flags & 1 != 0) && image + LOCK_STATE != 0 {
                call(image + LOCK_STATE, &[d.id, 0]);
            }
        }
        call(image + OPEN_RATIO, &[d.id, u64::from((if open { 1.0f32 } else { 0.0 }).to_bits()), 0, 2]);
    }
}

/// Locks it, or takes that back, as VC Network does with the doors of a home that
/// isn't his.
///
/// # Safety
/// As [`drive`].
pub(crate) unsafe fn lock(image: usize, d: &Door, on: bool) {
    if image + DOOR_FLAGS != 0 && d.stands().is_some_and(|s| (s.flags & 1 != 0) != on) {
        // SAFETY: by contract; a live door, by its own id.
        unsafe { call(image + DOOR_FLAGS, &[d.id, 1, 1, u64::from(on), 0]) };
        tracing::info!("jail: the cell's door locked {on}: {:x?}", d.stands());
    }
}

#[test]
fn how_far_open() {
    assert_eq!((half(0x3c00), half(0xbc00), half(0x3800), half(0)), (1.0, 1.0, 0.5, 0.0));
}
