//! What the makers share: the ground and line probes. As `call`, on the room maker's script thread.
use super::{LOS_PROBE, SHAPE_RESULT, call, place, unplace};
use crate::modaddr::Addr;

type Pos = [f32; 3];
type Entity = [u64; 2];
const NONE: Entity = [0; 2];

const GROUND_Z: Addr = Addr(0x3e8_5910);

// As in shopphotos::ground and shopphotos::sight. A missing probe result
// must never be taken as permission to put the skids on the ground.
pub(super) unsafe fn ground(image: usize, p: Pos) -> Option<f32> {
    let (mut z, mut normal) = ([0u64; 4], [0u64; 4]);
    let q = place(p);
    // SAFETY: maker thread, outputs each have room for a whole vector.
    let ok = unsafe { call(image + GROUND_Z, &[q[0], q[1], z.as_mut_ptr() as u64, normal.as_mut_ptr() as u64])[0] & 0xff != 0 };
    let z = f32::from_bits(z[0] as u32);
    (ok && z.is_finite() && z > -10.0 && z < 550.0).then_some(z)
}

/// Keep the result code so an unfinished probe can be distinguished from
/// an obstruction.
pub(super) unsafe fn probe(image: usize, a: Pos, b: Pos, ignore: Entity) -> Result<(), u32> {
    // SAFETY: same maker thread and coordinates as the caller's LOS test.
    match unsafe { probe_hit(image, a, b, ignore, 0) }? {
        None => Ok(()),
        Some(_) => Err(2),
    }
}

unsafe fn probe_hit(image: usize, a: Pos, b: Pos, ignore: Entity, options: u64) -> Result<Option<Pos>, u32> {
    unsafe { probe_against(image, a, b, ignore, 511, options) }
}

pub(super) unsafe fn probe_against(image: usize, a: Pos, b: Pos, ignore: Entity, mask: u64, options: u64) -> Result<Option<Pos>, u32> {
    let (a, b) = (place(a), place(b));
    let (mut hit, mut end, mut normal, mut entity) = ([0u64; 4], [0u64; 4], [0u64; 4], [0u64; 4]);
    // SAFETY: synchronous LOS probe, including its ignored two-cell entity.
    unsafe {
        let h = call(image + LOS_PROBE, &[a[0], a[1], b[0], b[1], mask, ignore[0], ignore[1], options])[0];
        let status = call(
            image + SHAPE_RESULT,
            &[h, hit.as_mut_ptr() as u64, end.as_mut_ptr() as u64, normal.as_mut_ptr() as u64, entity.as_mut_ptr() as u64, 0],
        )[0] as u32;
        if status != 2 { return Err(status); }
        Ok((hit[0] as u32 != 0).then(|| unplace(&end)))
    }
}

// The ground native can return the soil below a spawned platform: the
// height of the slab itself.
pub(super) unsafe fn pad_surface(image: usize, x: f32, y: f32) -> Option<f32> {
    let z = super::islandclear::PAD[2];
    // SAFETY: same maker and ray options as the island survey.
    let p = unsafe { probe_hit(image, [x, y, z + 0.5], [x, y, z - 0.25], NONE, 7) }.ok()??;
    ((p[2] - z).abs() <= 0.20).then_some(p[2])
}

