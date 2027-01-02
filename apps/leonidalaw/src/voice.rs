//! A line said by a person's own voice (VC Network's shopdrunk.rs).

pub(crate) use crate::shop::joaat;

/// What SAY is told, by 32-bit words (read in the title at 0x4c0d280 and
/// 0x2aaa9e0): 2, 3 a POINTER to the line's name, or none; 4 the line's hash,
/// taken before the name when it is there; 5 another voice's hash, or 0; 7 the
/// hash of how it is said. dev302 had the hash where the pointer goes: the
/// title read from it, faulted and stood still (2026-12-30 06:17 UTC).
pub(crate) fn to_say(line: u32) -> [u64; 32] {
    let mut block = [0u64; 32];
    block[2] = u64::from(line);
    block[3] = u64::from(joaat(b"SPEECH_PARAMS_FORCE")) << 32;
    block
}
