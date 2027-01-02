//! Whether the story has him: a mission, an objective of the title's, a cutscene.

use crate::modaddr::Addr;
use crate::shop::call;
use crate::shoprooms::{read, read_u64};

const CUTSCENE: Addr = Addr(0x4bf_56c0);
const ON_MISSION: Addr = Addr(0x9e4_0e38);
/// The objective line's record: its text at +0x130, whether it shows at +0x535.
const HUD_LOG: Addr = Addr(0x9e2_4de8);

/// # Safety
/// On a script thread.
pub(crate) unsafe fn now(image: usize) -> bool {
    // SAFETY: by contract; a native without an argument.
    image + ON_MISSION != 0 && read(image + ON_MISSION, 1).is_some_and(|b| b.first() == Some(&1)) || image + CUTSCENE != 0 && unsafe { call(image + CUTSCENE, &[]) }[0] & 0xff != 0
}

pub(crate) fn objective(image: usize) -> bool {
    if image + HUD_LOG == 0 {
        return false;
    }
    let Some(at) = read_u64(image + HUD_LOG).filter(|&p| p != 0) else { return false };
    let byte = |o: usize| read(at as usize + o, 1).and_then(|b| b.first().copied());
    byte(0x535) == Some(1) && byte(0x130).is_some_and(|b| b != 0)
}
