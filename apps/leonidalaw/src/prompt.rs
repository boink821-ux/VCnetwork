//! One button prompt of the game's own at a place in the world, held to do
//! something (out of VC Network's shophud.rs, where each step was found).

use crate::modaddr::Addr;
use crate::shop::call;

pub(crate) use crate::shopnames::read;

const CREATE_PROMPT: Addr = Addr(0x450_4dd0);
const ADD_PROMPT_FLAG: Addr = Addr(0x44f_bf20);
const ADD_ACTION_FLAG: Addr = Addr(0x44f_bf70);
/// The progress of a hold, 0 to 1.
const PROGRESS: Addr = Addr(0x450_1100);
const GET_ACTION: Addr = Addr(0x44f_bfc0);
const SET_ACTION_TEXT: Addr = Addr(0x450_77b0);
const REMOVE_PROMPT: Addr = Addr(0x450_a780);
const COMPLETED: Addr = Addr(0x44f_f740);
/// The handle pool of prompts and actions (FUN_1408bc570).
const HANDLE_POOL: Addr = Addr(0x98f_84a0);
const NEEDED: [Addr; 9] = [CREATE_PROMPT, ADD_PROMPT_FLAG, ADD_ACTION_FLAG, PROGRESS, GET_ACTION, SET_ACTION_TEXT, REMOVE_PROMPT, COMPLETED, HANDLE_POOL];

const DEFINITION: u64 = 0xaf7c_55a7;
const ACTION: u64 = 0x8646_6347;
const PROMPT_FLAG: u64 = 0xf98f_e819;
const ACTION_FLAGS: [u64; 7] = [0x2661_375d, REACH, 0x3a2a_b99a, 0x82f8_d523, 0xc567_1ae9, 0x1e51_4b43, 0x46fe_161c];
const REACH: u64 = 0x2eee_ad62;

#[repr(C)]
struct TextObject {
    vtable: *const TextFn,
    text: [u8; 512],
}

type TextFn = extern "win64" fn(*const TextObject, u32) -> *const u8;

extern "win64" fn text_of(object: *const TextObject, _flag: u32) -> *const u8 {
    // SAFETY: only called on a TextObject of `with_text`, while it lives.
    unsafe { (*object).text.as_ptr() }
}

extern "win64" fn no_text(_object: *const TextObject, _flag: u32) -> *const u8 {
    std::ptr::null()
}

static VTABLE: [TextFn; 8] = [no_text, no_text, no_text, text_of, no_text, no_text, no_text, no_text];

#[repr(C)]
struct TextValue {
    unused: [u64; 3],
    object: *const TextObject,
}

/// Calls `f` with a script value holding `text` (our own short lines).
fn with_text<R>(text: &str, f: impl FnOnce(u64) -> R) -> R {
    let mut object = TextObject { vtable: VTABLE.as_ptr(), text: [0; 512] };
    let mut end = text.len().min(511);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    object.text[..end].copy_from_slice(&text.as_bytes()[..end]);
    let value = TextValue { unused: [0; 3], object: &object };
    f(&value as *const TextValue as u64)
}

/// The object behind a prompt or action id, as the game finds it.
fn object(image: usize, id: u32) -> Option<usize> {
    if id.wrapping_add(1) <= 1 {
        return None;
    }
    let u64_in = |b: &[u8], o: usize| b.get(o..o + 8).map_or(0, |c| u64::from_le_bytes(c.try_into().unwrap_or_default()) as usize);
    let u32_in = |b: &[u8], o: usize| b.get(o..o + 4).map_or(0, |c| u32::from_le_bytes(c.try_into().unwrap_or_default()));
    let pool = u64_in(&read(image + HANDLE_POOL, 8)?, 0);
    let head = read(pool, 0x38)?;
    let (base, stride, flags, mask) = (u64_in(&head, 0), u32_in(&head, 8) as usize, u64_in(&head, 0x28), u32_in(&head, 0x30));
    let slot = (id >> 8) as usize;
    let word = u32_in(&read(flags + slot * 4, 4)?, 0);
    if !word & mask != 0 || (word ^ (id << 24)) & 0x7f00_0000 != 0 || base == 0 {
        return None;
    }
    Some(u64_in(&read(base + 0x18 + slot * stride, 8)?, 0)).filter(|&o| o != 0)
}

pub(crate) struct Prompt {
    prompt: u32,
    action: u32,
    text: String,
    /// It was done at the last look: told once for each hold.
    done: bool,
    last: f32,
}

/// Whether a hold ended between two looks: the game puts the progress back to 0
/// at its end.
fn ended(last: f32, now: f32) -> bool {
    now >= 0.999 || last >= 0.85 && now < 0.2
}

/// Shows `text` at `at` and says whether it was held to its end since the last
/// look.
///
/// # Safety
/// On a script thread, the same one for as long as the prompt is there.
pub(crate) unsafe fn held(image: usize, shown: &mut Option<Prompt>, at: [f32; 3], text: &str) -> bool {
    if NEEDED.iter().any(|&a| image + a == 0) {
        return false;
    }
    // SAFETY: by contract, throughout.
    unsafe {
        if shown.as_ref().is_some_and(|p| object(image, p.action).is_none()) {
            *shown = None;
        }
        let Some(p) = shown else {
            let [xy, z] = crate::shoprooms::place(at);
            let prompt = call(image + CREATE_PROMPT, &[DEFINITION, xy, z, 0, 0, 0, 0, 1, 0, 0, 0, 0])[0] as u32;
            if prompt == 0 {
                return false;
            }
            call(image + ADD_PROMPT_FLAG, &[u64::from(prompt), PROMPT_FLAG]);
            let action = call(image + GET_ACTION, &[u64::from(prompt), ACTION])[0] as u32;
            with_text(&larp_i18n::tr(text), |v| call(image + SET_ACTION_TEXT, &[u64::from(action), v]));
            for f in ACTION_FLAGS {
                call(image + ADD_ACTION_FLAG, &[u64::from(action), f]);
            }
            tracing::info!("prompt {prompt:#x}, action {action:#x}: {text}");
            *shown = Some(Prompt { prompt, action, text: text.to_owned(), done: true, last: 0.0 });
            return false;
        };
        if p.text != text {
            with_text(&larp_i18n::tr(text), |v| call(image + SET_ACTION_TEXT, &[u64::from(p.action), v]));
            text.clone_into(&mut p.text);
        }
        let progress = f32::from_bits(call(image + PROGRESS, &[u64::from(p.action)])[0] as u32);
        let done = call(image + COMPLETED, &[u64::from(p.action)])[0] & 0xff != 0 || ended(p.last, progress);
        let now = done && !p.done;
        (p.done, p.last) = (done, progress);
        if now {
            tracing::info!("prompt {:#x}: held: {}", p.prompt, p.text);
        }
        now
    }
}

/// # Safety
/// As [`held`].
pub(crate) unsafe fn gone(image: usize, shown: &mut Option<Prompt>) {
    if let Some(p) = shown.take()
        && object(image, p.action).is_some()
    {
        // SAFETY: by contract; it is still there.
        unsafe { call(image + REMOVE_PROMPT, &[u64::from(p.prompt)]) };
    }
}

#[test]
fn only_a_whole_hold_counts() {
    assert!(ended(0.9, 0.0) && ended(0.5, 1.0));
    assert!(!ended(0.6, 0.0) && !ended(0.9, 0.95) && !ended(0.0, 0.0));
}
