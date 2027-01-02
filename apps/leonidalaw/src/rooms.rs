//! The title's pools, script programs and things, as VC Network's shoprooms.rs
//! has them (taken from there: what the police use, no more), and the script
//! thread our cars, troopers and papers are made on.

pub(crate) use crate::shop::call;
use crate::modaddr::Addr;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

#[path = "../../larp/src/shopcops.rs"]
pub(crate) mod cops;
#[path = "../../larp/src/shoppins.rs"]
pub(crate) mod pins;
pub(crate) mod police;
#[path = "speedo.rs"]
mod speedo;

#[path = "parts.rs"]
mod parts;
pub(crate) use parts::{alley, bribes, hands, hits, lottest, staff};

#[cfg(target_os = "linux")]
use larp_loader::win::{GetCurrentProcess, ReadProcessMemory};
#[cfg(windows)]
unsafe extern "system" {
    fn GetCurrentProcess() -> isize;
    fn ReadProcessMemory(process: isize, at: usize, to: *mut u8, len: usize, read: *mut usize) -> i32;
}

pub(crate) const IS_MODEL_IN_CDIMAGE: Addr = Addr(0x446_99e0);

pub(crate) const NOT_CARRIABLE: Addr = Addr(0x44c_11c0);

pub(crate) const FREEZE_ENTITY_POSITION: Addr = Addr(0x3c0_8a00);

/// START_EXPENSIVE_SYNCHRONOUS_SHAPE_TEST_LOS_PROBE (from 2, to 2, flags,
/// ignore entity 2, options) and GET_SHAPE_TEST_RESULT (handle, hit*, end*,
/// normal*, entity*, bool) [D: 0x144462e00, 0x14445f390].
pub(crate) const LOS_PROBE: Addr = Addr(0x446_2e00);

pub(crate) const SHAPE_RESULT: Addr = Addr(0x445_f390);

/// The title's entity -> script handle (entity*, out 16 bytes, 2 = make one
/// if it has none) [D: FUN_1402a6520, as GET_CLOSEST_OBJECT_OF_TYPE uses it].
pub(crate) const ENTITY_HANDLE: Addr = Addr(0x2a_6520);

/// The ped pool's owner pointer (CptnTrainer's PED_POOL_RVA; type 3 entries, run 141).
pub(crate) const PED_POOL: Addr = Addr(0xabb_6918);

/// The vehicle pool's owner pointer (CptnTrainer's VEHICLE_POOL_RVA; a pool
/// found by its entries' type bytes held no vehicle models: run 662 read
/// heap pointers there).
pub(crate) const VEHICLE_POOL_OWNER: Addr = Addr(0xabb_e8c8);

/// VI_CREATE_OBJECT_ASYNC (0xb5d931480f975ee7) and its V2, the ped and
/// model-request ones (watched only).
pub(crate) const CREATE_OBJECT: Addr = Addr(0x4c1_29c0);

pub(crate) const DELETE_OBJECT: Addr = Addr(0x4c1_2de0);

pub(crate) const DOES_ENTITY_EXIST: Addr = Addr(0x3c0_7510);

/// GET_ID_OF_THIS_THREAD, GET_HASH_OF_THIS_SCRIPT_NAME.
pub(crate) const THREAD_ID: Addr = Addr(0x446_8ff0);

/// IS_THREAD_ACTIVE (thread id, bool) [D: 0x144469a40].
pub(crate) const IS_THREAD_ACTIVE: Addr = Addr(0x446_9a40);

pub(crate) const SCRIPT_HASH: Addr = Addr(0x445_e0b0);

/// Entries of the title's script entity table the mod always leaves free
/// for the game (its own peds, vehicles and props: see INTERIORS.md, the
/// table's headroom runs). Every mod prop takes one entry; a request is
/// refused while it would leave fewer than this free. Other spawners of the
/// mod (photos, the bag) should use the same check (`script_pool`).
pub(crate) const RESERVE_FOR_GAME: i32 = 120;

/// The scripts' "Native" module (RSGS.Core: PropMethods.CreateAsync calls
/// VI_CREATE_OBJECT_ASYNC there with its own Task<Prop>, run 141's watch).
pub(crate) const NATIVE_MODULE: u32 = 0x4839_1b87;

/// The script task types: a type's id is MurmurHash3_x64_128 (low 64, seed
/// 0, case kept) of its full name: "System.Threading.Tasks.Task`1<RSGS.Core.Ped>"
/// gives 0x50c400f33d4a0d55, CptnTrainer's PED_TASK [checked here]; the type
/// names of the creation natives are scripthook-vi's NativeDB's [C].
pub(crate) const PED_TASK: u64 = 0x50c4_00f3_3d4a_0d55;

/// "System.Threading.Tasks.Task`1<RSGS.Core.Prop>": VI_CREATE_OBJECT_ASYNC's.
pub(crate) const PROP_TASK: u64 = 0x5a67_ca80_1eb4_3ec7;

/// The title's task pin and unpin [D: they hold a task in the script
/// context's pin table, TLS block +0x1470 +0x1608] (CptnTrainer's RVAs,
/// matched in this build).
pub(crate) const TASK_PIN: Addr = Addr(0x381_a110);

pub(crate) const TASK_UNPIN: Addr = Addr(0x205_d410);

/// `len` bytes at `at`, or none if any cannot be read.
pub(crate) fn read(at: usize, len: usize) -> Option<Vec<u8>> {
    if at < 0x1_0000 || at >> 47 != 0 || len == 0 || len > 0x40_0000 {
        return None;
    }
    let mut to = vec![0u8; len];
    let mut got = 0usize;
    // SAFETY: writes at most `len` bytes into `to`; fails, not faults, on
    // memory that cannot be read.
    let ok = unsafe { ReadProcessMemory(GetCurrentProcess(), at, to.as_mut_ptr(), len, &mut got) };
    (ok != 0 && got == len).then_some(to)
}

pub(crate) fn u64_at(b: &[u8], at: usize) -> u64 {
    b.get(at..at + 8).map_or(0, |c| u64::from_le_bytes([c[0], c[1], c[2], c[3], c[4], c[5], c[6], c[7]]))
}

pub(crate) fn u32_at(b: &[u8], at: usize) -> u32 {
    b.get(at..at + 4).map_or(0, |c| u32::from_le_bytes([c[0], c[1], c[2], c[3]]))
}

pub(crate) fn i16_at(b: &[u8], at: usize) -> i16 {
    b.get(at..at + 2).map_or(0, |c| i16::from_le_bytes([c[0], c[1]]))
}

pub(crate) fn f32_at(b: &[u8], at: usize) -> f32 {
    f32::from_bits(u32_at(b, at))
}

pub(crate) fn read_u64(at: usize) -> Option<u64> {
    read(at, 8).map(|b| u64_at(&b, 0))
}

/// A place as natives take it: x and y in the first cell, z in the second.
pub(crate) fn place(v: [f32; 3]) -> [u64; 2] {
    [u64::from(v[0].to_bits()) | u64::from(v[1].to_bits()) << 32, u64::from(v[2].to_bits())]
}

pub(crate) fn unplace(r: &[u64]) -> [f32; 3] {
    [f32::from_bits(r[0] as u32), f32::from_bits((r[0] >> 32) as u32), f32::from_bits(r[1] as u32)]
}

pub(crate) fn dist(a: [f32; 3], b: [f32; 3]) -> f32 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

pub(crate) fn switch(name: &str) -> Option<String> {
    larp_core::given::var(name).filter(|v| !v.trim().is_empty())
}

/// The calling thread's script block: the TLS slot whose +0x1478 holds a
/// script thread (one of the title's script-thread vtables).
pub(crate) fn script_block(image: usize) -> Option<usize> {
    #[cfg(target_os = "linux")]
    if !larp_loader::win::title_thread() {
        return None;
    }
    let t: usize;
    // SAFETY: reads the thread's own TLS array pointer (gs:[0x58] on x64
    // Windows); nothing is written.
    unsafe { std::arch::asm!("mov {}, gs:[0x58]", out(reg) t, options(nostack, readonly, preserves_flags)) };
    let slots = read(t, 64 * 8)?;
    (0..64).find_map(|i| {
        let b = u64_at(&slots, i * 8) as usize;
        let thread = read_u64(b + 0x1478)? as usize;
        let vt = read_u64(thread)? as usize;
        // Reads only from here on, so any vtable in the title will do; the
        // known ones are logged (thread_kind).
        (vt >= image && vt < image + 0xb20_0000).then_some(b)
    })
}

/// The program of the calling thread's innermost script frame, by reads
/// only (what the thread's vtable slot 4 answers [D: FUN_14192d3c0 calls
/// it]; frame layout from scripthook-vi [C]: thread +0x40 frames base, +0x48
/// current frame, 56-byte frames, +0x08 program, +0x18 locals, 0 on engine
/// frames; a program has version 111 at +0x18).
pub(crate) fn program(image: usize) -> Option<usize> {
    let block = script_block(image)?;
    let thread = read_u64(block + 0x1478)? as usize;
    let h = read(thread, 0x60)?;
    let (base, mut f) = (u64_at(&h, 0x40) as usize, u64_at(&h, 0x48) as usize);
    for _ in 0..64 {
        if f < base || f == 0 {
            return None;
        }
        let fr = read(f, 0x20)?;
        if u64_at(&fr, 0x18) != 0 {
            let prog = u64_at(&fr, 8) as usize;
            let version = read(prog + 0x18, 2).map_or(0, |b| u16::from_le_bytes([b[0], b[1]]));
            return (version == 111).then_some(prog);
        }
        f -= 56;
    }
    None
}

/// A program's name hash (+0x10).
pub(crate) fn program_name(prog: usize) -> u32 {
    read(prog + 0x10, 4).map_or(0, |b| u32_at(&b, 0))
}

/// Every type of a program: (index, record, hash).
pub(crate) fn types(prog: usize) -> Vec<(u32, usize, u64)> {
    let mut out = Vec::new();
    let (Some(tab), Some(head)) = (read_u64(prog + 0x148), read(prog + 0x144, 4)) else { return out };
    let n = u32_at(&head, 0).min(256) as usize;
    let Some(entries) = read(tab as usize, n * 24) else { return out };
    for i in 0..n {
        let m = u64_at(&entries, i * 24) as usize;
        let (first, end) = (u32_at(&entries, i * 24 + 16), u32_at(&entries, i * 24 + 20));
        if end <= first || end - first > 20_000 {
            continue;
        }
        let Some(recs) = read_u64(m + 0x30).map(|v| v as usize) else { continue };
        let Some(all) = read(recs, (end - first) as usize * 0x88) else { continue };
        for k in 0..(end - first) as usize {
            out.push((first + k as u32, recs + k * 0x88, u64_at(&all, k * 0x88 + 0x10)));
        }
    }
    out
}

pub(crate) fn token_of(prog: usize, hash: u64) -> Option<u32> {
    types(prog).into_iter().find(|t| t.2 == hash).map(|t| t.0)
}

/// The program `prog` imports under name hash `name` (its import table:
/// 24-byte entries, +0x00 the program, +0x08 its name hash; entry 0 is the
/// program itself).
pub(crate) fn import_program(prog: usize, name: u32) -> Option<usize> {
    let (tab, head) = (read_u64(prog + 0x148)? as usize, read(prog + 0x144, 4)?);
    let n = (u32_at(&head, 0) as usize).min(4096);
    let entries = read(tab, n * 24)?;
    (0..n).find(|&i| u32_at(&entries, i * 24 + 8) == name).map(|i| u64_at(&entries, i * 24) as usize).filter(|&p| p != 0)
}

/// The calling thread's script thread (TLS block +0x1478).
pub(crate) fn script_thread(image: usize) -> Option<usize> {
    let b = script_block(image)?;
    read_u64(b + 0x1478).map(|t| t as usize).filter(|&t| t != 0)
}

/// Runs `f` with one script frame of program `prog` pushed on the calling
/// thread's script thread, so that natives resolve script types through
/// `prog` (what the thread's vtable slot 4 answers: the innermost frame
/// with locals). The frame is popped after. Thread layout [C: scripthook-vi
/// vi_script.h, "PushProgramFrame", re-made here]: +0x40 frames base, +0x48
/// current frame, +0x58 frames end, +0x70 locals top, +0x90 stack top;
/// 56-byte frames {pc, program, args, locals, saved locals top}; a
/// program's code at +0xe8. Why [M, run 141]: a Task<Prop> made with the
/// type index of the calling program 0x17ca1d94 got that program's runtime
/// type, whose objects the collector sizes at 0x10 bytes; the creation
/// wrote its status at +0x12 and its entity at +0x28, over the next
/// object, and the collector's sweep (FUN_14558f170) faulted 4 s later.
/// The game's own calls make their Task<Prop> in the Native module.
///
/// # Safety
/// On a script thread of the title, inside a native call (the VM is not
/// running this thread's frames meanwhile).
pub(crate) unsafe fn with_program<R>(image: usize, prog: usize, f: impl FnOnce() -> R) -> Option<R> {
    let t = script_thread(image)?;
    let h = read(t, 0x98)?;
    let (base, cur, end) = (u64_at(&h, 0x40) as usize, u64_at(&h, 0x48) as usize, u64_at(&h, 0x58) as usize);
    let (locals, stack) = (u64_at(&h, 0x70) as usize, u64_at(&h, 0x90) as usize);
    let code = read_u64(prog + 0xe8)? as usize;
    if base == 0 || cur == 0 || locals == 0 || stack == 0 || code == 0 || cur + 56 < base || (cur + 56 - base) % 56 != 0 {
        return None;
    }
    let frame = cur + 56;
    if frame + 56 > end {
        return None;
    }
    // SAFETY: the next frame slot of this thread's own frame area (checked
    // in bounds above), unused while this thread is inside a native call;
    // the current frame pointer is put back before returning.
    unsafe {
        std::ptr::write_bytes(frame as *mut u8, 0, 56);
        *(frame as *mut usize) = code;
        *((frame + 0x08) as *mut usize) = prog;
        *((frame + 0x10) as *mut usize) = stack;
        *((frame + 0x18) as *mut usize) = locals;
        *((frame + 0x20) as *mut usize) = locals;
        *((t + 0x48) as *mut usize) = frame;
    }
    let r = f();
    // SAFETY: as above.
    unsafe { *((t + 0x48) as *mut usize) = cur };
    Some(r)
}

/// A pool owner block: +0 storage, +8 stride, +0xc capacity, +0x28 flags
/// (u32 per slot), +0x30 mask (a slot is live when flags & mask == mask).
#[derive(Clone, Copy)]
pub(crate) struct Pool {
    rva: usize,
    storage: usize,
    stride: usize,
    capacity: usize,
    flags: usize,
    mask: u32,
}

pub(crate) fn pool_from(rva: usize, owner: usize) -> Option<Pool> {
    let h = read(owner, 0x38)?;
    let p = Pool { rva, storage: u64_at(&h, 0) as usize, stride: u32_at(&h, 8) as usize, capacity: u32_at(&h, 0xc) as usize, flags: u64_at(&h, 0x28) as usize, mask: u32_at(&h, 0x30) };
    (p.storage > 0x1_0000 && p.storage >> 47 == 0 && (0x20..=0x4000).contains(&p.stride) && (4..=400_000).contains(&p.capacity) && p.flags > 0x1_0000 && p.mask != 0 && p.mask & p.mask.wrapping_add(1) == 0)
        .then_some(p)
}

impl Pool {
    /// The first bytes of the thing `handle` stands for, while it is there.
    pub(crate) fn entry(&self, handle: u32) -> Option<Vec<u8>> {
        let i = (handle & 0x1_ffff) as usize;
        if i >= self.capacity || self.stride < 0x80 {
            return None;
        }
        let flags = u32_at(&read(self.flags + i * 4, 4)?, 0);
        if flags & self.mask != self.mask || flags & 0x07fe_0000 != handle & 0xfffe_0000 {
            return None;
        }
        read(self.storage + i * self.stride, 0x80)
    }
}

pub(crate) fn live(p: &Pool) -> Vec<usize> {
    let Some(f) = read(p.flags, p.capacity * 4) else { return Vec::new() };
    (0..p.capacity).filter(|&i| u32_at(&f, i * 4) & p.mask == p.mask).collect()
}

/// The first 0x90 bytes of a pool's entries, for a pass over all of them:
/// read many at a time. (One system call for each of 3,400 objects took 2 to 4
/// ms, once a second at that: a small regular stutter, 2026-12-23.)
#[derive(Default)]
pub(crate) struct Rows {
    first: usize,
    count: usize,
    bytes: Vec<u8>,
}

impl Rows {
    const LEN: usize = 0x90;

    fn at(&mut self, p: &Pool, k: usize) -> Option<[u8; Self::LEN]> {
        if k >= p.capacity {
            return None;
        }
        if k < self.first || k >= self.first + self.count {
            // To the end of the last entry's part that is looked at only.
            let count = (0x1_0000 / p.stride).clamp(1, p.capacity - k);
            self.count = 0;
            if let Some(b) = read(p.storage + k * p.stride, (count - 1) * p.stride + Self::LEN) {
                (self.first, self.count, self.bytes) = (k, count, b);
            } else {
                // (A part that cannot be read: this entry alone.)
                return read(p.storage + k * p.stride, Self::LEN)?.try_into().ok();
            }
        }
        let from = (k - self.first) * p.stride;
        self.bytes.get(from..from + Self::LEN)?.try_into().ok()
    }
}

pub(crate) fn entity_place(b: &[u8]) -> [f32; 3] {
    [f32_at(b, 0x70) + f32::from(i16_at(b, 0x7c)) * 32.0, f32_at(b, 0x74) + f32::from(i16_at(b, 0x7e)) * 32.0, f32_at(b, 0x78)]
}

/// The vehicles within `r` m of `at` (flat distance): model key, place and
/// the entry's address in the vehicle pool (an entity a script handle can be
/// made for).
pub(crate) fn vehicles_near(image: usize, at: [f32; 3], r: f32) -> Vec<(u64, [f32; 3], usize)> {
    let mut out = Vec::new();
    let Some(p) = read_u64(image + VEHICLE_POOL_OWNER).and_then(|o| pool_from(VEHICLE_POOL_OWNER.0, o as usize)) else { return out };
    let mut rows = Rows::default();
    for i in live(&p) {
        let e = p.storage + i * p.stride;
        let Some(b) = rows.at(&p, i) else { continue };
        let pos = entity_place(&b);
        if pos.iter().all(|v| v.is_finite()) && ((pos[0] - at[0]).powi(2) + (pos[1] - at[1]).powi(2)).sqrt() < r {
            out.push((read_u64(u64_at(&b, 0x20) as usize + 0x60).unwrap_or(0), pos, e));
        }
    }
    out
}

/// A script handle for a pool entity (an entry of `vehicles_near`); zero if
/// none could be made.
///
/// # Safety
/// On a script thread, inside a native call; `entry` a live pool entry.
pub(crate) unsafe fn entity_handle(image: usize, entry: usize) -> [u64; 2] {
    let mut h = [0u64; 2];
    // SAFETY: the title's own function on a live entity of its pool, on a
    // script thread (by contract); it writes 16 bytes.
    let handle: extern "win64" fn(usize, *mut u64, i32) = unsafe { std::mem::transmute(image + ENTITY_HANDLE) };
    handle(entry, h.as_mut_ptr(), 2);
    h
}

/// The people of the ped pool within `r` m of `at` (the player, standing
/// there, left out): script handle, model key, place.
///
/// # Safety
/// As `call`, on a script thread.
pub(crate) unsafe fn people_within(image: usize, at: [f32; 3], r: f32) -> Vec<([u64; 2], u64, [f32; 3])> {
    let mut v = Vec::new();
    let Some(p) = read_u64(image + PED_POOL).and_then(|o| pool_from(PED_POOL.0, o as usize)) else { return v };
    let mut rows = Rows::default();
    for i in live(&p) {
        let e = p.storage + i * p.stride;
        let Some(b) = rows.at(&p, i) else { continue };
        let place = entity_place(&b);
        if b.get(0x30) != Some(&3) || dist(place, at) > r || dist(place, at) < 0.3 {
            continue;
        }
        let mut h = [0u64; 2];
        // SAFETY: the title's own function on a live ped of its pool, on a
        // script thread; it writes 16 bytes.
        let handle: extern "win64" fn(usize, *mut u64, i32) = unsafe { std::mem::transmute(image + ENTITY_HANDLE) };
        handle(e, h.as_mut_ptr(), 2);
        if h != [0; 2] {
            v.push((h, read_u64(u64_at(&b, 0x20) as usize + 0x60).unwrap_or(0), place));
        }
    }
    v
}

pub(crate) fn script_pool(image: usize) -> Option<(i32, u32)> {
    let p = read_u64(image + Addr(0x7bc_4fd8))? as usize;
    let b = read(p, 0x40)?;
    Some((u32_at(&b, 0x10) as i32, u32_at(&b, 0x0c)))
}

/// The title's table of entities registered with scripts (free list at
/// title+0x7bc4fd8 [D: int14, FUN_140cb5900]: +0x08 entry size, +0x0c [G]
/// its capacity, +0x10 entries in use). Every prop the mod makes takes one;
/// when the free list is empty the title stops on an assert (run 179: 250
/// props made, then the trap at title+0xcb5a5b).
/// Whether one more script entity may be asked for now: the check every
/// spawner of the mod goes through (the rooms' maker has its own copy that
/// also counts its requests still out). True when the table cannot be read
/// (as before the guard) or `LARP_ROOMS_GUARD=0`.
pub(crate) fn spawn_allowed(image: usize) -> bool {
    if switch("LARP_ROOMS_GUARD").as_deref() == Some("0") {
        return true;
    }
    match script_pool(image) {
        Some((in_use, capacity)) if capacity > 0 => in_use < capacity as i32 - RESERVE_FOR_GAME,
        _ => true,
    }
}

/// One ray from `a` to `b` against the map (flags 1): the hit distance.
///
/// # Safety
/// As `call`.
pub(crate) unsafe fn ray(image: usize, a: [f32; 3], b: [f32; 3], flags: u64) -> Option<(f32, [f32; 3])> {
    let (pa, pb) = (place(a), place(b));
    // SAFETY: by contract; buffers of 32 bytes for each out pointer.
    unsafe {
        let h = call(image + LOS_PROBE, &[pa[0], pa[1], pb[0], pb[1], flags, 0, 0, 7])[0];
        let (mut hit, mut end, mut normal, mut ent) = ([0u64; 4], [0u64; 4], [0u64; 4], [0u64; 4]);
        call(image + SHAPE_RESULT, &[h, hit.as_mut_ptr() as u64, end.as_mut_ptr() as u64, normal.as_mut_ptr() as u64, ent.as_mut_ptr() as u64, 0]);
        if hit[0] & 0xff == 0 {
            return None;
        }
        let e = unplace(&end);
        Some((dist(a, e), e))
    }
}

/// MurmurHash3_x64_128 (Austin Appleby, public domain), seed 0: the low 64
/// bits, the title's model key of a (lower-cased) name. Written here from
/// the algorithm; checked against keys the game uses (prop_am_tv_04a
/// 0x5e8929157760868e).
pub(crate) fn mm3(text: &str) -> u64 {
    const C1: u64 = 0x87c3_7b91_1142_53d5;
    const C2: u64 = 0x4cf5_ad43_2745_937f;
    fn fmix(mut k: u64) -> u64 {
        k ^= k >> 33;
        k = k.wrapping_mul(0xff51_afd7_ed55_8ccd);
        k ^= k >> 33;
        k = k.wrapping_mul(0xc4ce_b9fe_1a85_ec53);
        k ^ (k >> 33)
    }
    let d = text.as_bytes();
    let (mut h1, mut h2) = (0u64, 0u64);
    let blocks = d.len() / 16;
    let word = |b: &[u8]| b.iter().rev().fold(0u64, |a, &x| a << 8 | u64::from(x));
    for i in 0..blocks {
        let k1 = word(&d[i * 16..i * 16 + 8]).wrapping_mul(C1).rotate_left(31).wrapping_mul(C2);
        h1 ^= k1;
        h1 = h1.rotate_left(27).wrapping_add(h2).wrapping_mul(5).wrapping_add(0x52dc_e729);
        let k2 = word(&d[i * 16 + 8..i * 16 + 16]).wrapping_mul(C2).rotate_left(33).wrapping_mul(C1);
        h2 ^= k2;
        h2 = h2.rotate_left(31).wrapping_add(h1).wrapping_mul(5).wrapping_add(0x3849_5ab5);
    }
    let tail = &d[blocks * 16..];
    if tail.len() > 8 {
        h2 ^= word(&tail[8..]).wrapping_mul(C2).rotate_left(33).wrapping_mul(C1);
    }
    if !tail.is_empty() {
        h1 ^= word(&tail[..tail.len().min(8)]).wrapping_mul(C1).rotate_left(31).wrapping_mul(C2);
    }
    h1 ^= d.len() as u64;
    h2 ^= d.len() as u64;
    h1 = h1.wrapping_add(h2);
    h2 = h2.wrapping_add(h1);
    h1 = fmix(h1);
    h2 = fmix(h2);
    h1.wrapping_add(h2)
}

#[derive(PartialEq, Clone, Copy, Debug)]
pub(crate) enum PropState {
    Asked,
    Making,
    /// Still being made 6 s on: the visit no longer waits for it, but its
    /// task stays pinned and polled (unpinned while the engine still works
    /// on it, the collector could free it under the native's later writes;
    /// run 141's kind of heap damage) and its result, if any, is placed or
    /// deleted (run 155: 23 of 28 props still loading after 6 s).
    Late,
    Made,
    Failed,
    Deleted,
}

/// The script thread the props are made and deleted on, its program and
/// the creation task index there.
#[derive(Clone, Copy)]
pub(crate) struct Maker {
    thread: u32,
    script: u32,
    token: u32,
    hash: u64,
    /// The program the creation runs as (the Native module).
    native: usize,
}

/// A thing for a hand: a license, a ticket.
pub(crate) struct Prop {
    pub(crate) model: u64,
    pub(crate) at: [f32; 3],
    task: usize,
    holder: [u64; 4],
    since: u64,
    pub(crate) entity: [u64; 2],
    pub(crate) state: PropState,
    /// It goes then.
    pub(crate) until: u64,
    thread: u32,
    tries: u32,
    pub(crate) channel: u8,
}

impl Prop {
    /// (As in VC Network; ours are never put down and belong to no room.)
    pub(crate) fn new(model: u64, at: [f32; 3], _heading: f32, _nosnap: bool, _room: Option<usize>, until: u64, now: u64) -> Self {
        Prop { model, at, task: 0, holder: [0; 4], since: now, entity: [0; 2], state: PropState::Asked, until, thread: 0, tries: 0, channel: 0 }
    }
}

struct Rooms {
    maker: Option<Maker>,
    checked: u64,
    bad_threads: Vec<u32>,
    props: Vec<Prop>,
    generation: u64,
    stopped: bool,
}

/// A thing asked for here was refused at once: this script thread may own none.
pub(crate) static REFUSED: AtomicBool = AtomicBool::new(false);

static STATE: Mutex<Rooms> = Mutex::new(Rooms { maker: None, checked: 0, bad_threads: Vec::new(), props: Vec::new(), generation: 0, stopped: false });

/// About ten times a second, on a script thread inside a native call: the thread
/// our things are made on is found, and the police's work done there.
///
/// # Safety
/// As `call`; `me` is the player's ped.
pub(crate) unsafe fn tick(image: usize, me: [u64; 2], now: u64) {
    let Ok(mut guard) = STATE.try_lock() else { return };
    let s = &mut *guard;
    let generation = crate::modsave::generation();
    if s.generation != generation {
        // (What was made went with the save, what was being made was let go.)
        s.generation = generation;
        s.props.clear();
        // (And its script threads; the numbers are used again.)
        s.maker = None;
        s.bad_threads.clear();
    }
    // SAFETY: by contract, throughout.
    unsafe {
        let thread = call(image + THREAD_ID, &[])[0] as u32;
        if let Some(m) = s.maker.filter(|_| now >= s.checked + 2_000) {
            s.checked = now;
            if call(image + IS_THREAD_ACTIVE, &[u64::from(m.thread), 0])[0] & 0xff == 0 {
                tracing::info!("rooms: script thread {:#x} is gone: another one is taken", m.thread);
                s.bad_threads.push(m.thread);
                s.maker = None;
            }
        }
        if s.maker.is_none() && !s.stopped && !s.bad_threads.contains(&thread)
            && let Some(prog) = program(image)
        {
            let native = if program_name(prog) == NATIVE_MODULE { Some(prog) } else { import_program(prog, NATIVE_MODULE) };
            if let Some((native, token)) = native.and_then(|n| token_of(n, PROP_TASK).map(|t| (n, t))) {
                let script = call(image + SCRIPT_HASH, &[])[0] as u32;
                tracing::info!("rooms: what is made here is made on script thread {thread:#x}, script {script:#010x}");
                s.maker = Some(Maker { thread, script, token, hash: PROP_TASK, native });
            }
        }
        let Some(maker) = s.maker.filter(|m| m.thread == thread) else { return };
        police::maker_tick(image, maker, me, &mut s.props, now);
        speedo::maker_tick(image, me, now);
        crate::jail::maker_tick(image, me, now);
        if props(image, maker, &mut s.props, now) {
            s.stopped = true;
            s.maker = None;
        }
        if REFUSED.swap(false, Ordering::Relaxed) {
            tracing::info!("rooms: script thread {:#x} may own nothing: another one is taken", maker.thread);
            s.bad_threads.push(maker.thread);
            s.maker = None;
        }
    }
}

/// What is asked for is made, one at a time, and what is done with goes. True: a
/// task was not what it should be, and nothing more is made.
///
/// # Safety
/// As `call`, on the maker's thread.
unsafe fn props(image: usize, maker: Maker, all: &mut Vec<Prop>, now: u64) -> bool {
    /// So long at most till one is there.
    const MAKES_MS: u64 = 30_000;
    // SAFETY: by contract, throughout.
    unsafe {
        for p in all.iter_mut() {
            match p.state {
                PropState::Making => {
                    if !pins::holds(&p.holder) {
                        p.state = PropState::Failed;
                        continue;
                    }
                    let Some(b) = read(p.task, 0x40) else { continue };
                    let status = b.get(0x12).copied().unwrap_or(0);
                    if !matches!(status, 5..=7) && now < p.since + MAKES_MS {
                        continue;
                    }
                    let entity = [u64_at(&b, 0x28), u64_at(&b, 0x30)];
                    pins::let_go(image, p.holder.as_mut_ptr());
                    let there = entity[0] != 0 && call(image + DOES_ENTITY_EXIST, &entity)[0] & 0xff != 0;
                    if there {
                        call(image + FREEZE_ENTITY_POSITION, &[entity[0], entity[1], 1]);
                        (p.entity, p.state) = (entity, PropState::Made);
                    } else if status == 5 && entity[0] == 0 && now < p.since + 400 && p.tries < 6 {
                        // (A thread that may own nothing: asked again on another.)
                        p.state = PropState::Asked;
                        REFUSED.store(true, Ordering::Relaxed);
                    } else {
                        p.state = PropState::Failed;
                        tracing::info!("rooms: prop {:#x} not made, status {status}, {} ms", p.model, now - p.since);
                    }
                }
                PropState::Made if p.until <= now => {
                    if call(image + DOES_ENTITY_EXIST, &p.entity)[0] & 0xff != 0 {
                        let mut h = p.entity;
                        if p.thread != maker.thread {
                            // (Made by a script that is gone.)
                            call(image + alley::MISSION_ENTITY, &[h[0], h[1], 1, 1]);
                        }
                        call(image + DELETE_OBJECT, &[h.as_mut_ptr() as u64]);
                    }
                    p.state = PropState::Deleted;
                }
                PropState::Asked if p.until <= now => p.state = PropState::Deleted,
                _ => {}
            }
        }
        if REFUSED.load(Ordering::Relaxed) {
            return false;
        }
        all.retain(|p| !matches!(p.state, PropState::Deleted | PropState::Failed));
        if !spawn_allowed(image) {
            return false;
        }
        let Some(p) = all.iter_mut().find(|p| p.state == PropState::Asked) else { return false };
        let q = place(p.at);
        let cells = [p.model, q[0], q[1], 0, 1, 0, 0, 0, 0, 0, u64::from(maker.token)];
        let mut holder = [0u64; 4];
        let task = with_program(image, maker.native, || {
            let task = call(image + CREATE_OBJECT, &cells)[0] as usize;
            if task != 0 {
                pins::hold(image, holder.as_mut_ptr(), task as u64);
            }
            task
        })
        .unwrap_or(0);
        (p.task, p.holder, p.since, p.thread, p.tries) = (task, holder, now, maker.thread, p.tries + 1);
        if task == 0 || holder[0] as u32 == 0 {
            p.state = PropState::Failed;
            return false;
        }
        p.state = PropState::Making;
        // (Its type must be the Native module's own, or its end writes over
        // somebody else's memory.)
        let header = read_u64(task).unwrap_or(0) as usize;
        if !(maker.native..maker.native + 0x400_0000).contains(&header) {
            tracing::warn!("rooms: a task of another type: nothing is made any more");
            return true;
        }
        false
    }
}

/// The current character's item (4f31c2d3): the wallet's holder's parent
/// [M run 129: the wallet path is character c83ae766 / 7b78a969 58dd14da /
/// ed7f9a66 f8248dc6].
///
/// # Safety
/// As `carried`.
pub(crate) unsafe fn character(image: usize, inventory: u32) -> Option<[u32; 4]> {
    // SAFETY: by contract.
    unsafe {
        let pocket = crate::goods::carried(image, inventory, crate::shopmoney::CASH);
        let all = crate::shopmoney::stacks(image, inventory);
        all.iter().filter(|c| c.count == pocket).find_map(|w| {
            let wallet = crate::shop::get_item(image, inventory, w.parent)?;
            let holder = crate::shop::get_item(image, inventory, wallet.parent)?;
            let ch = crate::shop::get_item(image, inventory, holder.parent)?;
            (ch.id == 0x4f31_c2d3).then_some(ch.guid)
        })
    }
}
