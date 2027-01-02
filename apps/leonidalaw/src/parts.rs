//! Small parts taken from VC Network's files of these names.

/// Natives for people, and the clips of a hand-over (shopalley.rs).
pub(crate) mod alley {
    use super::super::call;
    use crate::modaddr::Addr;
    
    type Entity = [u64; 2];

    pub(crate) const DOES_EXIST: Addr = Addr(0x3c0_7510);

    pub(crate) const GET_COORDS: Addr = Addr(0x3c0_9d00);

    pub(crate) const MISSION_ENTITY: Addr = Addr(0x3c1_2f00);

    pub(crate) const BLOCK_EVENTS: Addr = Addr(0x4bd_5cb0);

    pub(crate) const KEEP_TASK: Addr = Addr(0x4bd_95e0);

    pub(crate) const DELETE_PED: Addr = Addr(0x4bc_9280);

    pub(crate) const DEAD_OR_DYING: Addr = Addr(0x4bd_0030);

    pub(crate) const GIVE_LOADOUT: Addr = Addr(0x4a8_7ea0);

    pub(crate) const LOADOUT: u64 = 0xad84_84f0;

    pub(crate) const LOADOUT_STAGE: u64 = 0x0665_32dd;

    pub(crate) const CLEAR_TASKS: Addr = Addr(0x44b_d630);

    /// REQUEST_ANIM_DICT, HAS_ANIM_DICT_LOADED (dict) and
    /// PLAY_ENTITY_SCRIPTED_ANIM (entity 2, settings).
    pub(crate) const ASK_DICT: Addr = Addr(0x446_9de0);

    pub(crate) const HAS_DICT: Addr = Addr(0x446_9400);

    pub(crate) const PLAY_CLIP: Addr = Addr(0x44c_15b0);

    /// The title's own hand-over of a small thing, his side and the buyer's (names
    /// from DurtyFree's gta-vi-data-dumps, 2026-12-24).
    pub(crate) const GIVE_DICT: &[u8] = b"gameplay@interaction_ped@handover@sml_item_generic@hand@give@default@stand@to_stand@hold_rh_mid@rh";

    pub(crate) const TAKE_DICT: &[u8] = b"gameplay@interaction_ped@handover@sml_item_generic@hand@receive@default@stand@from_stand@hold_rh_mid@rh";

    pub(crate) const HAND_CLIP: &[u8] = b"base";

    /// Asks for the two clips of a hand-over (a cop's at a car's window too).
    ///
    /// # Safety
    /// As `maker_tick`.
    pub(crate) unsafe fn hand_clips(image: usize) {
        if image + ASK_DICT != 0 {
            for d in [GIVE_DICT, TAKE_DICT] {
                // SAFETY: by contract.
                unsafe { call(image + ASK_DICT, &[u64::from(crate::shop::joaat(d))]) };
            }
        }
    }

    /// `who` holds something out, or takes it: whether the clip was there.
    ///
    /// # Safety
    /// As `maker_tick`; `who` is there.
    pub(crate) unsafe fn hand_clip(image: usize, who: Entity, gives: bool) -> bool {
        let dict = crate::shop::joaat(if gives { GIVE_DICT } else { TAKE_DICT });
        // SAFETY: by contract; the settings as in `hands`.
        unsafe {
            if image + HAS_DICT == 0 || image + PLAY_CLIP == 0 || call(image + HAS_DICT, &[u64::from(dict)])[0] & 0xff == 0 {
                return false;
            }
            let mut b = Block(clip_block(dict, crate::shop::joaat(HAND_CLIP)));
            call(image + PLAY_CLIP, &[who[0], who[1], b.0.as_mut_ptr() as u64]);
        }
        true
    }

    #[repr(align(16))]
    pub(crate) struct Block([u8; 0x100]);

    /// The settings of one clip, once, as the title's scripts fill them (vicehook's
    /// `playClip`): behind 8 bytes of header the dictionary, the clip, 1.0 at 12
    /// and 16, the blends at 24 and 28, no end at 32, the flags at 48, -1.0 at 72.
    pub(crate) fn clip_block(dict: u32, clip: u32) -> [u8; 0x100] {
        let mut b = [0u8; 0x100];
        let mut put = |at: usize, v: &[u8]| b[8 + at..8 + at + v.len()].copy_from_slice(v);
        put(0, &dict.to_le_bytes());
        put(4, &clip.to_le_bytes());
        put(12, &1.0f32.to_le_bytes());
        put(16, &1.0f32.to_le_bytes());
        put(24, &0.25f32.to_le_bytes());
        put(28, &0.25f32.to_le_bytes());
        put(32, &(-1i32).to_le_bytes());
        put(48, &0u64.to_le_bytes());
        put(56, &1u64.to_le_bytes());
        put(64, &0x8000u64.to_le_bytes());
        put(72, &(-1.0f32).to_le_bytes());
        b
    }
}

/// Things in a hand (shophands.rs).
pub(crate) mod hands {
    use super::super::{FREEZE_ENTITY_POSITION, IS_MODEL_IN_CDIMAGE, NOT_CARRIABLE, Prop, PropState, call, mm3, place};
    use crate::modaddr::Addr;
    
    type Entity = [u64; 2];

    /// ATTACH_ENTITY_TO_ENTITY (entity 2, entity 2, bone, offset 2, rotation 2 in
    /// radians, four flags, rotation order); GET_ENTITY_BONE_INDEX_BY_NAME.
    pub(crate) const ATTACH: Addr = Addr(0x3c0_5b90);

    pub(crate) const BONE_INDEX: Addr = Addr(0x3c0_9b00);

    /// Our props among the rooms' own, by their channel.
    pub(crate) const CASH: u8 = 201;

    pub(crate) const PAPER: &str = "prop_am_paper_bag_01a";

    pub(crate) const ENVELOPE: &str = "prop_am_com_cash_envelope_pocket_01a";

    /// One thing, by its channel.
    ///
    /// # Safety
    /// As the rooms' `call`.
    pub(crate) unsafe fn ask_one(image: usize, props: &mut Vec<Prop>, at: [f32; 3], (channel, name): (u8, &str), now: u64) {
        if !props.iter().any(|p| p.channel == channel && p.until > now) {
            let model = mm3(name);
            // SAFETY: by contract.
            if unsafe { call(image + IS_MODEL_IN_CDIMAGE, &[model])[0] } & 0xff == 0 {
                tracing::warn!("hands: {name} is not in the game");
                return;
            }
            let mut p = Prop::new(model, [at[0], at[1], at[2] - 4.0 - f32::from(channel - CASH)], 0.0, true, None, u64::MAX, now);
            p.channel = channel;
            props.push(p);
        }
    }

    /// The thing of `channel` into the right hand of `who`.
    ///
    /// # Safety
    /// As `give`.
    pub(crate) unsafe fn holds(image: usize, props: &[Prop], channel: u8, what: &str, who: Entity, now: u64) {
        let Some(p) = props.iter().find(|p| p.channel == channel && p.until > now && p.state == PropState::Made) else {
            tracing::info!("hands: the {what} is not there yet, they go on without it");
            return;
        };
        let e = p.entity;
        // SAFETY: by contract.
        unsafe {
            let bone = call(image + BONE_INDEX, &[who[0], who[1], u64::from(crate::shop::joaat(b"skel_r_hand"))])[0] as i32;
            if bone <= 0 {
                tracing::warn!("hands: no right hand for the {what}");
                return;
            }
            let (off, turn) = grip(p.model);
            let (off, turn) = (place(off), place(turn));
            call(image + NOT_CARRIABLE, &e);
            call(image + FREEZE_ENTITY_POSITION, &[e[0], e[1], 0]);
            // (No collision: it must not push either of them.)
            call(image + ATTACH, &[e[0], e[1], who[0], who[1], bone as u64, off[0], off[1], turn[0], turn[1], 0, 0, 0, 0, 2]);
        }
        tracing::info!("hands: the {what} is in a hand");
    }

    /// The things of these channels put away.
    pub(crate) fn drops(props: &mut [Prop], channels: &[u8], now: u64) {
        for p in props.iter_mut().filter(|p| channels.contains(&p.channel) && p.until > now) {
            p.until = now;
        }
    }

    /// Where a thing is held, in the hand's own axes, and how it is turned.
    pub(crate) fn grip(model: u64) -> ([f32; 3], [f32; 3]) {
        let quarter = std::f32::consts::FRAC_PI_2;
        if model == mm3(PAPER) {
            ([0.03, 0.0, -0.01], [quarter * 2.0, 0.0, 0.0])
        } else if model == mm3(ENVELOPE) {
            ([0.05, 0.015, -0.035], [0.0; 3])
        } else {
            // Between finger and thumb.
            ([0.10, 0.06, -0.08], [quarter, quarter, 0.0])
        }
    }
}

/// A person made (shopstaff.rs).
pub(crate) mod staff {
    use super::super::{PED_TASK, TASK_PIN, TASK_UNPIN, call, place, read_u64, spawn_allowed, token_of, with_program};
    use crate::modaddr::Addr;

    pub(crate) const CREATE_PED: Addr = Addr(0x4bc_8dc0);

    pub(crate) fn f(v: f32) -> u64 {
        u64::from(v.to_bits())
    }

    /// Start one staff request at foot height, with a heading in degrees.
    ///
    /// # Safety
    /// On the maker thread. The caller must unpin a returned task exactly once.
    pub(crate) unsafe fn ask(image: usize, maker: super::super::Maker, model: u64, at: [f32; 4]) -> Option<(usize, [u64; 4])> {
        if !spawn_allowed(image) || image + TASK_PIN == 0 || image + TASK_UNPIN == 0 {
            return None;
        }
        let token = token_of(maker.native, PED_TASK)?;
        let q = place([at[0], at[1], at[2]]);
        // The task's heading cell takes radians (run 735).
        let cells = [model, q[0], q[1], f(at[3].to_radians()), 0, 1, 0, 0, 0, 1, 0, 0, u64::from(token)];
        unsafe {
            let mut holder = [0u64; 4];
            let task = with_program(image, maker.native, || {
                let t = call(image + CREATE_PED, &cells)[0] as usize;
                if t != 0 {
                    let pin = |h: *mut u64, t: u64| crate::shoprooms::pins::hold(image, h, t);
                    pin(holder.as_mut_ptr(), t as u64);
                }
                t
            })
            .unwrap_or(0);
            if task == 0 || holder[0] as u32 == 0 {
                tracing::warn!("staff: model {model:#x} not asked (task {task:#x})");
                return None;
            }
            // As for bodyguards, only poll a Task<Ped> from the Native module.
            let header = read_u64(task).unwrap_or(0) as usize;
            if !(maker.native..maker.native.saturating_add(0x400_0000)).contains(&header) {
                let unpin = |h: *mut u64| crate::shoprooms::pins::let_go(image, h);
                unpin(holder.as_mut_ptr());
                tracing::warn!("staff: unexpected task type for model {model:#x}");
                return None;
            }
            Some((task, holder))
        }
    }
}

/// A car made, and its plate (shoplottest.rs).
pub(crate) mod lottest {
    use super::super::{call, place, read, read_u64, token_of, u32_at, u64_at, with_program};
    use crate::modaddr::Addr;

    pub(crate) const DOES_EXIST: Addr = Addr(0x3c0_7510);

    pub(crate) const CREATE_VEHICLE: Addr = Addr(0x4a8_0260);

    /// "System.Threading.Tasks.Task`1<RSGS.Core.Vehicle>".
    pub(crate) const VEHICLE_TASK: u64 = 0xb160_382e_3f59_ff92;

    /// The title's own lookups (no side effects): a script handle to its
    /// CVehicle (FUN_140d35050), a vehicle's id (+0x9c) to its mod component
    /// (FUN_144e68150). Read only; for the plate's bytes.
    pub(crate) const VEHICLE_OF_HANDLE: Addr = Addr(0xd3_5050);

    pub(crate) const MOD_COMPONENT: Addr = Addr(0x4e6_8150);

    pub(crate) fn f(v: f32) -> u64 {
        u64::from(v.to_bits())
    }

    /// The plate's 8 bytes mirrored in the vehicle's mod component (+0x508 [C]).
    ///
    /// # Safety
    /// On a script thread; `v` a live vehicle.
    pub(crate) unsafe fn plate_bytes(image: usize, v: [u64; 2]) -> Option<[u8; 8]> {
        let at = image + VEHICLE_OF_HANDLE;
        let comp = image + MOD_COMPONENT;
        if at < 0x1_0000 || comp < 0x1_0000 {
            return None;
        }
        // SAFETY: the title's own lookups, read only (no writes in either: their
        // disassembly), on a script thread with a live handle.
        unsafe {
            let of_handle: extern "win64" fn(*const u64) -> usize = std::mem::transmute(at);
            let veh = of_handle(v.as_ptr());
            if veh == 0 {
                return None;
            }
            let id = u32_at(&read(veh + 0x9c, 4)?, 0);
            let component: extern "win64" fn(u32) -> usize = std::mem::transmute(comp);
            let mc = component(id);
            if mc == 0 {
                return None;
            }
            let b = read(mc + 0x508, 8)?;
            let mut out = [0u8; 8];
            out.copy_from_slice(&b);
            Some(out)
        }
    }

    /// Starts a vehicle on the maker thread: (task, pin holder).
    ///
    /// # Safety
    /// As `call`, on the maker thread.
    pub(crate) unsafe fn start_vehicle(image: usize, native: usize, key: u64, at: [f32; 4]) -> Option<(usize, [u64; 4])> {
        let token = token_of(native, VEHICLE_TASK)?;
        let q = place([at[0], at[1], at[2] + 0.5]);
        let cells: Vec<u64> = vec![key, 0, 0, 0xffff_ffff_0000_0000, q[0], q[1], f(at[3].to_radians()), 0x1_0100, 0, 1, 0xbf80_0000_0000_0000, 0, 0, u64::from(token)];
        let mut holder = [0u64; 4];
        // SAFETY: by contract: the title's creation native with the cells its own
        // calls pass (shopphotos.rs), the task pinned until polled done.
        let task = unsafe {
            with_program(image, native, || {
                let r = call(image + CREATE_VEHICLE, &cells);
                let task = r[0] as usize;
                if task != 0 {
                    let pin = |h: *mut u64, t: u64| crate::shoprooms::pins::hold(image, h, t);
                    pin(holder.as_mut_ptr(), task as u64);
                }
                task
            })
        }
        .unwrap_or(0);
        let header = read_u64(task).unwrap_or(0) as usize;
        let typed = (native..native + 0x400_0000).contains(&header);
        (task != 0 && holder[0] as u32 != 0 && typed).then_some((task, holder))
    }

    /// A task polled: None while it runs; Some(entity or zeros, status) when done.
    ///
    /// # Safety
    /// As `call`; `task` pinned by `holder`, unpinned here when done.
    pub(crate) unsafe fn poll(image: usize, task: usize, holder: &mut [u64; 4], since: u64, now: u64) -> Option<([u64; 2], u8)> {
        // (Let go as a save was closed: nobody's any more.)
        if !crate::shoprooms::pins::holds(holder) {
            return Some(([0; 2], 0));
        }
        let b = read(task, 0x40)?;
        let status = b.get(0x12).copied().unwrap_or(0);
        if !(status == 5 || status == 6 || status == 7 || now > since + 30_000) {
            return None;
        }
        let entity = [u64_at(&b, 0x28), u64_at(&b, 0x30)];
        // SAFETY: by contract.
        unsafe {
            let unpin = |h: *mut u64| crate::shoprooms::pins::let_go(image, h);
            unpin(holder.as_mut_ptr());
            let exists = entity[0] != 0 && call(image + DOES_EXIST, &[entity[0], entity[1]])[0] & 0xff != 0;
            Some((if exists { entity } else { [0; 2] }, status))
        }
    }
}

/// The nearest road (shophits.rs).
pub(crate) mod hits {
    use super::super::{call, place, unplace};
    use crate::modaddr::Addr;
    
    type Pos = [f32; 3];

    pub(crate) const CLOSEST_NODE_HEADING: Addr = Addr(0x445_dbe0);

    /// The nearest road node: its place and heading in degrees.
    ///
    /// # Safety
    /// As `call`.
    pub(crate) unsafe fn node(image: usize, p: Pos) -> Option<[f32; 4]> {
        #[repr(align(16))]
        struct Out<T>(T);
        let (q, mut node, mut heading) = (place(p), Out([0u64; 4]), Out([0f32; 4]));
        // SAFETY: by contract; the native's own out cells.
        let found = unsafe { call(image + CLOSEST_NODE_HEADING, &[q[0], q[1], node.0.as_mut_ptr() as u64, heading.0.as_mut_ptr() as u64, 1, u64::from(3.0f32.to_bits()), 0])[0] } & 0xff != 0;
        let at = unplace(&node.0);
        // (Radians, says ViceHook; degrees in other builds.)
        let turn = if heading.0[0].abs() <= std::f32::consts::TAU + 0.01 { heading.0[0].to_degrees() } else { heading.0[0] };
        (found && at.iter().all(|v| v.is_finite()) && at != [0.0; 3]).then_some([at[0], at[1], at[2], turn])
    }
}

/// His stars taken away (shopbribes.rs).
pub(crate) mod bribes {
    use super::super::call;
    use crate::modaddr::Addr;

    /// GET_PLAYER_WANTED_LEVEL (ped 2) -> i32.
    pub(crate) const GET_WANTED: Addr = Addr(0x3e8_85a0);

    /// CLEAR_PLAYER_WANTED_LEVEL (ped 2).
    pub(crate) const CLEAR_WANTED: Addr = Addr(0x3e8_3400);

    /// SET_PLAYER_WANTED_LEVEL (ped 2, level): the test switch's raise.
    pub(crate) const SET_WANTED: Addr = Addr(0x3e9_1db0);

    /// SET_POLICE_IGNORE_PLAYER (ped 2, bool) (vise: toggles CWanted+0x10 bit 11).
    pub(crate) const POLICE_IGNORE: Addr = Addr(0x3e9_0ff0);

    /// GET_INVENTORY_ID_FROM_PED (ped 2): the money's inventory.
    pub(crate) const INVENTORY_ID_FROM_PED: Addr = Addr(0x3e8_a2d0);

    /// LAW::GET_WANTED_SCORE (ped 2) -> i32: the wanted state's score (+0x5f28,
    /// beside the level at +0x5f2c; the title's own read). Logged with the level:
    /// runs 767 and 776 showed a red star and a red map after a clear while the
    /// level read 0.
    pub(crate) const GET_WANTED_SCORE: Addr = Addr(0x3e8_8620);

    /// LAW::_GET_WANTED_INCIDENT_FOR_PED (ped 2, i32, bool) -> incident id, and
    /// LAW::_DISCARD_CRIMES_OF_PED (ped 2) [vise: estimate low]: the red star and
    /// red map that stay after a clear (runs 767, 776) may be an open incident;
    /// LARP_BRIBES_DISCARD=1 discards his crimes after a paid clear (a test).
    pub(crate) const INCIDENT_FOR_PED: Addr = Addr(0x3e8_8160);

    /// vise's "wipe all heat and ID" order (design\VISE-UPDATE-2026-12-12.md 2, lead
    /// 5), done at every paid clear: LAW::_CLEAR_CRIME_RECORD_FOR_PED (ped, true),
    /// _ABSOLVE_PED_CRIMES (ped, 0, handle 0), _ABSOLVE_PED_FROM_WITNESSES (ped,
    /// 0, true), _ABSOLVE_PED_RECOGNITION (ped, 0, handle 0), then
    /// _END_LAW_RESPONSE_FOR_PED (ped): the owner's play, a level back 1.5 s after
    /// a paid clear during a guard fight.
    pub(crate) const CLEAR_RECORD: Addr = Addr(0x3e8_2fa0);

    pub(crate) const ABSOLVE_CRIMES: Addr = Addr(0x3c0_40e0);

    pub(crate) const ABSOLVE_WITNESSES: Addr = Addr(0x3c0_4150);

    pub(crate) const ABSOLVE_RECOGNITION: Addr = Addr(0x3c0_41b0);

    pub(crate) const END_LAW_RESPONSE: Addr = Addr(0x3e8_24f0);

    /// The wanted level gone: set to 0 (the pending level too; CptnTrainer's clear
    /// sets the level before the clear), then CLEAR_PLAYER_WANTED_LEVEL.
    ///
    /// # Safety
    /// As `call`, on the hook's script thread.
    pub(crate) unsafe fn clear(image: usize, me: [u64; 2]) {
        // SAFETY: by contract.
        unsafe {
            call(image + SET_WANTED, &[me[0], me[1], 0]);
            call(image + CLEAR_WANTED, &[me[0], me[1]]);
            let before = (call(image + GET_WANTED_SCORE, &[me[0], me[1]])[0] as u32 as i32, call(image + INCIDENT_FOR_PED, &[me[0], me[1], 0, 0])[0] as u32 as i32);
            call(image + CLEAR_RECORD, &[me[0], me[1], 1]);
            call(image + ABSOLVE_CRIMES, &[me[0], me[1], 0, 0, 0]);
            call(image + ABSOLVE_WITNESSES, &[me[0], me[1], 0, 1]);
            call(image + ABSOLVE_RECOGNITION, &[me[0], me[1], 0, 0, 0]);
            call(image + END_LAW_RESPONSE, &[me[0], me[1]]);
            tracing::info!(
                "police: his record wiped (crimes, witnesses, recognition, the law's response): score {} -> {}, incident {} -> {}",
                before.0,
                call(image + GET_WANTED_SCORE, &[me[0], me[1]])[0] as u32 as i32,
                before.1,
                call(image + INCIDENT_FOR_PED, &[me[0], me[1], 0, 0])[0] as u32 as i32
            );
        }
    }

    /// VC Network keeps the police off him now (a bribe, the hurricane).
    pub(crate) fn left_alone() -> bool {
        crate::link::left_alone()
    }
}

