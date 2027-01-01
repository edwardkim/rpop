//! Interactive dungeon gadgets, traps, and falling floors faithfully ported from `MOVER.S`.
//!
//! Handles:
//! - Pressure plates (`pressplate`, `upressplate`) & `LINKLOC`/`LINKMAP` triggers
//! - Raising, holding, lowering, slamming, and jamming gates (`gate`)
//! - Opening/closing exit doors (`exit`)
//! - Shaking & detaching loose floors (`loose`) -> `Mob` falling slabs -> `rubble`
//! - Extending & retracting floor spikes (`spikes`)
//! - Cycling guillotine slicers (`slicer`)

use crate::audio::{AudioQueue, SoundId};
use crate::combat::Rng;
use crate::game::level::{Blueprint, NUM_ROOMS, ROOM_COLS, ROOM_ROWS, TILES_PER_ROOM};
use crate::physics::{BlockHit, KidState};
use crate::render::bgdata::*;
use crate::render::lists::{DrawLists, MidCmd, MidDrawKind, MidTable};
use crate::video::{ClipRect, HiresOp};

const REQ_MASK: u8 = 0x20;

const GATE_VEL: [u8; 9] = [0, 0, 0, 20, 40, 60, 80, 100, 120];
const MAX_GATE_VEL: i8 = 8;
const PP_TIMER: u8 = 5;
const SPIKE_TIMER: u8 = 15 + 128;
const SLICE_TIMER: u8 = 15;
const GATE_TIMER: u8 = GMAXVAL + 50; // 238
const LOOSE_TIMER: u8 = FFALLING; // 10
const WIGGLE_TIME: u8 = 4;
const EXIT_INC: u8 = 4;
const EMAXVAL: u8 = 43 * 4; // 172

const FF_ACCEL: i16 = 3;
const FF_TERM_VEL: i16 = 29;
const CRUMBLE_TIME: i16 = 2;
const DISAPPEAR_TIME: i16 = 2;

/// `BlockAy+1` for rows `0, 1, 2` (`TABLES.S`: `65-3=62`, `128-3=125`, `191-3=188`).
const BLOCK_AY: [i16; 3] = [62, 125, 188];

/// ADDTORCHES visits the visible room backwards, before CRUMBLE consumes RND.
fn start_room_animations(bp: &mut Blueprint, room: u8, rng: &mut Rng) {
    for loc in (0..TILES_PER_ROOM).rev() {
        let phase = match bp.tile(room, loc) {
            Some((TORCH, _)) => rng.next_u8() & 0x0f,
            Some((FLASK, spec)) => spec | (rng.next_u8() & 7),
            Some((SWORD, _)) => rng.next_u8() & 0x1f,
            _ => continue,
        };
        bp.set_spec(room, loc, phase);
    }
}

/// MOVER.S GETFLAMEFRAME chooses a different valid frame or steps forward.
fn next_flame(frame: u8, rng: &mut Rng) -> u8 {
    let count = TORCH_FLAME.len() as u8;
    let random = rng.next_u8();
    if random != frame && random < count {
        random
    } else if frame < count - 1 {
        frame + 1
    } else {
        0
    }
}

/// MOVER.S animates visible items in reverse registration order.
pub(crate) fn animate_room_tiles(bp: &mut Blueprint, room: u8, rng: &mut Rng) {
    for loc in 0..TILES_PER_ROOM {
        let phase = match bp.tile(room, loc) {
            Some((TORCH, frame)) => next_flame(frame, rng),
            Some((FLASK, spec)) => {
                let next = (spec & 0x1f) + 1;
                let frame = if usize::from(next) < BUBBLE_FRAMES.len() {
                    next
                } else {
                    1
                };
                (spec & 0xe0) | frame
            }
            Some((SWORD, 1)) => (rng.next_u8() & 0x3f) + 40,
            Some((SWORD, time)) => time.wrapping_sub(1),
            _ => continue,
        };
        bp.set_spec(room, loc, phase);
    }
}

/// SPECIALK.S LISTTORCHES/BURN keeps its own display phases and advances
/// one visible flame at a time without changing the simulation's tile state.
#[derive(Default)]
pub(crate) struct MusicTorches {
    pub cue: Option<SoundId>,
    flames: Vec<(usize, u8)>,
    cursor: usize,
}

impl MusicTorches {
    pub fn clear(&mut self) {
        self.cue = None;
        self.cursor = 0;
        self.flames.clear();
    }

    pub fn start(&mut self, bp: &Blueprint, room: u8, cue: SoundId) {
        self.clear();
        self.cue = Some(cue);
        for loc in (0..TILES_PER_ROOM).rev() {
            // The graphic is drawn one column to the right of its tile.
            if loc % ROOM_COLS == ROOM_COLS - 1 {
                continue;
            }
            if let Some((TORCH, frame)) = bp.tile(room, loc) {
                self.flames.push((loc, frame));
                if self.flames.len() == 8 {
                    break;
                }
            }
        }
    }

    pub fn burn(&mut self, rng: &mut Rng) -> Option<(usize, u8)> {
        let (loc, frame) = self.flames.get_mut(self.cursor)?;
        *frame = next_flame(*frame, rng);
        let next = (*loc, *frame);
        self.cursor = (self.cursor + 1) % self.flames.len();
        Some(next)
    }
}

/// Active transitional tile object (`trloc`, `trscrn`, `trdirec` in `MOVER.S`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Trob {
    pub room: u8,
    pub loc: u8, // 0..29
    /// Direction/state code (`-1` = stopped/purge, `0` = down, `1` = up/active, `2` = jam open, `>=3` = down fast).
    pub dir: i8,
}

/// Active falling floor mobile object (`mob*` in `MOVER.S`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FallingFloor {
    pub room: u8,
    /// Horizontal position in HGR bytes (`col * 4`).
    pub x_col: u8,
    /// Bottom Y scanline (`moby`).
    pub y: i16,
    /// Falling velocity (`>= 0` falling, `< 0` crumbling/disappearing countdown to `-1`).
    pub vel: i16,
    /// Current floor row (`0..=2`).
    pub row: u8,
}

/// Complete dynamic dungeon object manager (`MOVER.S`).
#[derive(Debug, Default, Clone)]
pub struct MoverState {
    pub trobs: Vec<Trob>,
    pub mobs: Vec<FallingFloor>,
    pub exit_open: bool,
    /// MOVER.S trobcount. A trap can finish moving and leave the list this tick.
    pub fast_redraw: bool,
}

impl MoverState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn clear(&mut self) {
        self.trobs.clear();
        self.mobs.clear();
        self.exit_open = false;
        self.fast_redraw = false;
    }

    /// TOPCTRL.S uses the same initialization order at level start and on a cut.
    pub(crate) fn enter_room(
        &mut self,
        bp: &mut Blueprint,
        level_num: u8,
        room: u8,
        row: i16,
        rng: &mut Rng,
    ) {
        self.trigger_slicers_on_row(bp, room, row);
        start_room_animations(bp, room, rng);
        self.crumble_ceiling(bp, level_num, room, rng);
    }

    fn add_trob(&mut self, room: u8, loc: u8, dir: i8) {
        if room == 0 || usize::from(room) > NUM_ROOMS || usize::from(loc) >= TILES_PER_ROOM {
            return;
        }
        if let Some(existing) = self
            .trobs
            .iter_mut()
            .find(|t| t.room == room && t.loc == loc)
        {
            existing.dir = dir;
            return;
        }
        if self.trobs.len() < 32 {
            self.trobs.push(Trob { room, loc, dir });
        }
    }

    fn add_mob(&mut self, mob: FallingFloor) {
        if self.mobs.len() < 16 {
            self.mobs.push(mob);
        }
    }

    /// `TRIGSPIKES` (`MOVER.S` lines 323-346).
    pub fn trig_spikes(&mut self, bp: &mut Blueprint, room: u8, loc: u8, audio: &mut AudioQueue) {
        let Some((obj, spec)) = bp.tile(room, usize::from(loc)) else {
            return;
        };
        if obj != SPIKES {
            return;
        }
        if spec == 0 {
            self.add_trob(room, loc, 1);
            audio.push(SoundId::SpikeOut);
        } else if (spec & 0x80) != 0 && spec != 0xFF {
            bp.set_spec(room, usize::from(loc), SPIKE_TIMER);
        }
    }

    /// `JAMSPIKES` (`MOVER.S` lines 354-358).
    pub fn jam_spikes(&mut self, bp: &mut Blueprint, room: u8, loc: u8) {
        bp.set_spec(room, usize::from(loc), 0xFF);
        self.add_trob(room, loc, -1);
    }

    /// `GETSPIKES` (`MOVER.S` lines 365-382): `0` = safe, `1` = extended, `2` = springing.
    #[inline]
    pub const fn get_spikes_status(spec: u8) -> u8 {
        if spec == 0 || spec == 0xFF {
            0
        } else if (spec & 0x80) != 0 {
            1
        } else if (spec as usize) < SPIKE_EXT {
            2
        } else {
            0
        }
    }

    /// `BREAKLOOSE` / `BREAKLOOSE1` (`MOVER.S` lines 389-415).
    pub fn break_loose(
        &mut self,
        bp: &mut Blueprint,
        room: u8,
        loc: u8,
        init_state: u8,
        audio: &mut AudioQueue,
    ) {
        if self.start_loose(bp, room, loc, init_state) {
            audio.push(SoundId::LooseFloorShake);
        }
    }

    fn start_loose(&mut self, bp: &mut Blueprint, room: u8, loc: u8, init_state: u8) -> bool {
        let Some((raw_type, spec)) = bp.raw_tile(room, usize::from(loc)) else {
            return false;
        };
        if (raw_type & 0x1F) != LOOSE || (raw_type & REQ_MASK) != 0 {
            return false;
        }
        if spec != 0 && (spec & 0x80) == 0 {
            return false; // already triggered
        }
        bp.set_spec(room, usize::from(loc), init_state);
        self.add_trob(room, loc, 0);
        self.fast_redraw = true;
        true
    }

    /// `SHAKEM` (`MOVER.S:2120-2169`): shakes loose floors on a given room row (skipped on Level 13!).
    pub fn shake_row(&mut self, bp: &mut Blueprint, level_num: u8, room: u8, row: u8) {
        if level_num == 13 || room == 0 || usize::from(row) >= ROOM_ROWS {
            return;
        }
        for col in 0..ROOM_COLS {
            let loc = (usize::from(row) * ROOM_COLS + col) as u8;
            if let Some((LOOSE, 0)) = bp.tile(room, usize::from(loc)) {
                bp.set_spec(room, usize::from(loc), 0x80);
                self.add_trob(room, loc, 0);
            }
        }
    }

    /// `CRUMBLE` (`SUBS.S:108-140`): on Level 13 entering Room 16 or 23, triggers loose tiles
    /// on row 2, cols `2..=7` of the room above (`scrnAbove`) with staggered negative countdowns.
    pub fn crumble_ceiling(&mut self, bp: &mut Blueprint, level_num: u8, room: u8, rng: &mut Rng) {
        if level_num != 13 || !(room == 16 || room == 23) {
            return;
        }
        let above = bp.room_links[usize::from(room) - 1].up;
        if above == 0 {
            return;
        }
        for col in (2..=7).rev() {
            let loc = 2 * ROOM_COLS + col;
            if let Some((LOOSE, _)) = bp.tile(above, loc) {
                // CRUMBLE draws even if BREAKLOOSE1 rejects the tile. Zero is valid.
                let delay = rng.next_u8() & 0x0f;
                self.start_loose(bp, above, loc as u8, delay.wrapping_neg());
            }
        }
    }

    /// `ADDSLICERS` (`SUBS.S:247-305`): starts slicers on the active room row, staggered
    /// `15, 12, 9, 6` so every newly triggered slicer begins safely retracted (`6..=15`).
    pub fn trigger_slicers_on_row(&mut self, bp: &mut Blueprint, room: u8, row: i16) {
        if room == 0 || !(0..3).contains(&row) {
            return;
        }
        let mut phase = SLICE_TIMER; // 15
        for col in 0..ROOM_COLS {
            let loc = (row as usize * ROOM_COLS + col) as u8;
            let Some((SLICER, spec)) = bp.tile(room, usize::from(loc)) else {
                continue;
            };
            let frame = spec & 0x7F;
            if frame == 0 || usize::from(frame) >= SLICER_RET {
                bp.set_spec(room, usize::from(loc), (spec & 0x80) | phase);
                self.add_trob(room, loc, 1);
                phase = if phase >= SLICER_RET as u8 + 3 {
                    phase - 3
                } else {
                    SLICE_TIMER
                };
            }
        }
    }

    /// CTRL.S CHECKPRESS handles both characters. Loose floor alerts on
    /// contact even if BREAKLOOSE rejects the tile. Ceiling hits bypass this.
    pub(crate) fn press_tile(
        &mut self,
        bp: &mut Blueprint,
        hit: BlockHit,
        alive: bool,
        audio: &mut AudioQueue,
    ) -> bool {
        let loc = (hit.by * 10 + hit.bx) as u8;
        match hit.obj_id {
            PRESSPLATE | UPRESSPLATE if alive => self.push_pp(bp, hit.room, loc, audio),
            PRESSPLATE | UPRESSPLATE => self.jam_pp(bp, hit.room, loc, audio),
            LOOSE => {
                self.break_loose(bp, hit.room, loc, 1, audio);
                true
            }
            _ => false,
        }
    }

    /// `PUSHPP` (MOVER.S:425–472). Only a fresh press alerts the guard,
    /// even though a held plate can still retrigger its linked objects.
    pub fn push_pp(
        &mut self,
        bp: &mut Blueprint,
        room: u8,
        loc: u8,
        audio: &mut AudioQueue,
    ) -> bool {
        let Some((pptype, link_idx)) = bp.tile(room, usize::from(loc)) else {
            return false;
        };
        if !matches!(pptype, PRESSPLATE | UPRESSPLATE | RUBBLE) {
            return false;
        }
        self.push_pp_inner(bp, room, loc, pptype, link_idx, audio)
    }

    /// `JAMPP` (MOVER.S:480–497). Returns the same guard signal as `push_pp`.
    pub fn jam_pp(
        &mut self,
        bp: &mut Blueprint,
        room: u8,
        loc: u8,
        audio: &mut AudioQueue,
    ) -> bool {
        let Some((orig_type, link_idx)) = bp.tile(room, usize::from(loc)) else {
            return false;
        };
        // JAMPP writes BlueSpec before PUSHPP1 reads the timer and link chain.
        // A body's weight clears an opener's link. A falling slab uses MAKERUBBLE.
        let (tile, spec, pptype) = match orig_type {
            PRESSPLATE => (DPRESSPLATE, link_idx, PRESSPLATE),
            UPRESSPLATE => (FLOOR, 0, RUBBLE),
            _ => return false,
        };
        bp.set_tile(room, usize::from(loc), tile, spec);
        self.push_pp_inner(bp, room, loc, pptype, spec, audio)
    }

    fn push_pp_inner(
        &mut self,
        bp: &mut Blueprint,
        room: u8,
        loc: u8,
        pptype: u8,
        link_idx: u8,
        audio: &mut AudioQueue,
    ) -> bool {
        let timer = bp.link_map[usize::from(link_idx)] & 0x1F;
        if timer == 31 {
            return false;
        }
        set_link_timer(bp, link_idx, PP_TIMER);
        let fresh = timer < 2;
        if fresh {
            self.add_trob(room, loc, 1);
            audio.push(SoundId::PlateDown);
        }
        self.trigger_linked(bp, link_idx, pptype);
        fresh
    }

    /// `trigger` (`MOVER.S` lines 506-619): walks `LINKLOC`/`LINKMAP` chain and activates gates/exits.
    fn trigger_linked(&mut self, bp: &mut Blueprint, mut idx: u8, pptype: u8) {
        for _ in 0..32 {
            let ll = bp.link_loc[usize::from(idx)];
            if ll == 0xFF {
                return;
            }
            let lm = bp.link_map[usize::from(idx)];
            let target_loc = ll & 0x1F;
            let target_room = ((lm & 0xE0) >> 3) | ((ll & 0x60) >> 5);
            let is_last = (ll & 0x80) != 0;

            if let Some((obj, spec)) = bp.tile(target_room, usize::from(target_loc)) {
                let dir = match obj {
                    GATE => trigger_gate(bp, target_room, target_loc, spec, pptype),
                    EXIT => {
                        if spec == 0 {
                            1
                        } else {
                            -1
                        }
                    }
                    _ => -1,
                };
                if dir >= 0 {
                    self.add_trob(target_room, target_loc, dir);
                }
            }

            if is_last || idx == 255 {
                break;
            }
            idx += 1;
        }
    }

    /// `entrance` + `CLOSEEXIT` (`TOPCTRL.S:1361-1378`, `MOVER.S:246-256`):
    /// finds the starting room's entrance `EXIT` door and slams it shut behind Kid.
    pub fn close_exit(&mut self, bp: &mut Blueprint, room: u8) {
        if room == 0 {
            return;
        }
        for loc in 0..30usize {
            if let Some((EXIT, _)) = bp.tile(room, loc) {
                bp.set_spec(room, loc, EMAXVAL);
                self.add_trob(room, loc as u8, 3);
                break;
            }
        }
    }

    /// `checkcrush` / `crushchar` (`MOVER.S:1903-1978`): tests active falling loose floors against Kid.
    pub fn check_crush_kid(
        &mut self,
        level_num: u8,
        kid: &mut KidState,
        audio: &mut AudioQueue,
    ) -> bool {
        // Only grounded actions can be crushed, including turns (MOVER.S:1952–1958).
        if !kid.alive || !matches!(kid.action, 0 | 1 | 7) {
            return false;
        }
        if level_num != 13 && (5..=14).contains(&kid.posn) {
            return false;
        }
        for mob in &mut self.mobs {
            if mob.vel <= 0 || mob.room != kid.room {
                continue;
            }
            let mob_bx = i16::from(mob.x_col / 4);
            if mob_bx == kid.block_x && mob.y > kid.y - 30 && mob.y < kid.y {
                kid.hp = kid.hp.saturating_sub(1);
                kid.y = crate::physics::floor_y_for(kid.block_y);
                kid.vel_y = 0;
                kid.vel_x = 0;
                kid.flash_rgb = Some([210, 20, 20]);
                kid.flash_ticks = 2;
                kid.hit_star_ticks = 3;
                audio.push(SoundId::Splat);
                mob.vel = -CRUMBLE_TIME;
                if kid.hp == 0 {
                    kid.alive = false;
                    kid.inverted = false;
                    kid.sword_drawn = 0;
                    kid.jump_seq(crate::anim::seqtable::SEQ_HARDLAND);
                } else if kid.posn == 109 {
                    // A crouching survivor takes the damage without restarting the pose.
                    return true;
                } else {
                    kid.jump_seq(crate::anim::seqtable::SEQ_CRUSH);
                }
                kid.anim_char(audio);
                return true;
            }
        }
        false
    }

    /// TOPCTRL.S:503–506 runs ANIMMOBS before ANIMTRANS. A slab can trigger a
    /// gate this tick, but a newly detached slab cannot move until the next.
    /// Returns whether any falling slab freshly depressed a plate.
    pub fn tick(
        &mut self,
        bp: &mut Blueprint,
        level_num: u8,
        kid: &KidState,
        is_palace: bool,
        audio: &mut AudioQueue,
    ) -> bool {
        let alert = self.tick_falling_floors(bp, level_num, is_palace, audio);
        self.fast_redraw = false;
        let count = self.trobs.len();
        for i in (0..count).rev() {
            let mut trob = self.trobs[i];
            if trob.dir < 0 {
                continue;
            }
            let Some((obj, mut state)) = bp.tile(trob.room, usize::from(trob.loc)) else {
                trob.dir = -1;
                self.trobs[i] = trob;
                continue;
            };

            match obj {
                PRESSPLATE | UPRESSPLATE => {
                    let timer = bp.link_map[usize::from(state)] & 0x1F;
                    let next = timer.saturating_sub(1);
                    set_link_timer(bp, state, next);
                    if next < 2 {
                        audio.push(SoundId::PlateUp);
                        trob.dir = -1;
                    }
                }
                GATE => {
                    animate_gate(&mut trob, &mut state, level_num, kid.room, audio);
                }
                EXIT => {
                    if animate_exit(&mut trob, &mut state, audio) {
                        self.exit_open = true;
                    }
                }
                SPIKES => {
                    // The high bit holds an idle countdown until retraction starts.
                    self.fast_redraw |= state & 0x80 == 0 || state == 0x81;
                    animate_spikes(&mut trob, &mut state);
                }
                LOOSE => {
                    // Level 13 ceiling tiles wait before beginning to shake.
                    self.fast_redraw |= level_num != 13 || state.wrapping_add(1) & 0x80 == 0;
                    if let Some(mob) =
                        animate_loose(bp, &mut trob, &mut state, level_num, is_palace)
                    {
                        self.add_mob(mob);
                    }
                }
                SPACE => {
                    self.fast_redraw = true;
                    trob.dir = -1;
                }
                SLICER => {
                    animate_slicer(
                        &mut trob,
                        &mut state,
                        kid.room,
                        kid.block_y,
                        kid.alive,
                        audio,
                    );
                    self.fast_redraw |= usize::from(state & 0x7f) < SLICER_RET;
                }
                _ => {
                    trob.dir = -1;
                }
            }

            bp.set_spec(trob.room, usize::from(trob.loc), state);
            self.trobs[i] = trob;
        }
        self.trobs.retain(|t| t.dir >= 0);
        alert
    }

    fn tick_falling_floors(
        &mut self,
        bp: &mut Blueprint,
        level_num: u8,
        is_palace: bool,
        audio: &mut AudioQueue,
    ) -> bool {
        let mut alert = false;
        let mut new_mobs = Vec::new();
        for i in 0..self.mobs.len() {
            let mut mob = self.mobs[i];
            if mob.vel < 0 {
                mob.vel += 1;
                self.mobs[i] = mob;
                continue;
            }

            if mob.vel < FF_TERM_VEL {
                mob.vel += FF_ACCEL;
            }
            mob.y += mob.vel;

            if mob.room == 0 {
                if mob.y >= 192 + 17 {
                    mob.vel = -DISAPPEAR_TIME;
                }
                self.mobs[i] = mob;
                continue;
            }

            if mob.y >= 0 && usize::from(mob.row) < 3 && mob.y >= BLOCK_AY[usize::from(mob.row)] {
                let bx = mob.x_col / 4;
                let loc = mob.row * 10 + bx;
                let (hit_obj, spec) = bp.tile(mob.room, usize::from(loc)).unwrap_or((SPACE, 0));

                if hit_obj == SPACE {
                    mob_pass_thru(bp, &mut mob);
                } else if hit_obj == LOOSE {
                    // Knock out loose floor below and spawn second falling floor!
                    let space_spec = if is_palace { 1 } else { 0 };
                    bp.set_tile(mob.room, usize::from(loc), SPACE, space_spec);
                    mob.vel /= 2;
                    let mut extra = mob;
                    extra.y += 6;
                    mob_pass_thru(bp, &mut extra);
                    new_mobs.push(extra);
                    mob_pass_thru(bp, &mut mob);
                } else {
                    // Crash on solid floor -> turn into rubble & trigger pressplates underneath
                    audio.push(SoundId::LooseFloorCrash);
                    self.shake_row(bp, level_num, mob.room, mob.row);
                    mob.y = BLOCK_AY[usize::from(mob.row)];
                    mob.vel = -CRUMBLE_TIME;
                    alert |= self.make_rubble(bp, mob.room, loc, hit_obj, spec, audio);
                }
            }

            self.mobs[i] = mob;
        }
        for m in new_mobs {
            self.add_mob(m);
        }
        self.mobs.retain(|m| m.vel != -1);
        alert
    }

    fn make_rubble(
        &mut self,
        bp: &mut Blueprint,
        room: u8,
        loc: u8,
        hit_obj: u8,
        spec: u8,
        audio: &mut AudioQueue,
    ) -> bool {
        match hit_obj {
            PRESSPLATE | UPRESSPLATE => {
                // MOVER.S:1862–1868 uses RUBBLE to jam linked gates open.
                let kind = if hit_obj == UPRESSPLATE {
                    RUBBLE
                } else {
                    PRESSPLATE
                };
                let alert = self.push_pp_inner(bp, room, loc, kind, spec, audio);
                bp.set_tile(room, usize::from(loc), RUBBLE, 0);
                alert
            }
            FLOOR | SPIKES | FLASK | TORCH => {
                bp.set_tile(room, usize::from(loc), RUBBLE, 0);
                false
            }
            _ => false,
        }
    }

    /// Adds visible falling floor MOBs into `DrawLists::mid` (`DrawFF` + `ATM` in `MOVER.S:2018`).
    pub fn push_mobs_to_draw_lists(&self, bp: &Blueprint, vis_room: u8, lists: &mut DrawLists) {
        let scrn_below = if vis_room >= 1 && usize::from(vis_room) <= 24 {
            bp.room_links[usize::from(vis_room) - 1].down
        } else {
            0
        };
        // ADDMOBS walks the table backwards. A slab can still overlap the
        // bottom of this screen when its anchor has passed scanline 191.
        for mob in self.mobs.iter().rev() {
            let draw_y = if mob.room == vis_room && (0..192 + 17).contains(&mob.y) {
                mob.y
            } else if scrn_below != 0 && mob.room == scrn_below && (-17..17).contains(&mob.y) {
                mob.y + 192
            } else {
                continue;
            };
            let xco = i16::from(mob.x_col);
            let frame_idx = (FFALLING as usize).min(LOOSEA.len() - 1);
            let start = lists.mid.len();

            // A-section (mask + OR)
            lists.mid.push(MidCmd {
                xco,
                offset: 0,
                yco: draw_y - 3,
                image: MASKA[usize::from(FLOOR)],
                table: MidTable::BgCoded,
                op: HiresOp::And,
                mirror: false,
                kind: MidDrawKind::Lay,
                clip: ClipRect::FULL_SCREEN,
            });
            lists.mid.push(MidCmd {
                xco,
                offset: 0,
                yco: draw_y - 3,
                image: LOOSEA[frame_idx],
                table: MidTable::BgCoded,
                op: HiresOp::Ora,
                mirror: false,
                kind: MidDrawKind::Lay,
                clip: ClipRect::FULL_SCREEN,
            });
            // D-section (STA)
            lists.mid.push(MidCmd {
                xco,
                offset: 0,
                yco: draw_y,
                image: LOOSED[frame_idx],
                table: MidTable::BgCoded,
                op: HiresOp::Sta,
                mirror: false,
                kind: MidDrawKind::Lay,
                clip: ClipRect::FULL_SCREEN,
            });
            // B-section (ORA at xco + 4)
            lists.mid.push(MidCmd {
                xco: xco + 4,
                offset: 0,
                yco: draw_y - 4,
                image: LOOSEB,
                table: MidTable::BgCoded,
                op: HiresOp::Ora,
                mirror: false,
                kind: MidDrawKind::Lay,
                clip: ClipRect::FULL_SCREEN,
            });
            lists.record_falling_floor(start, mob.x_col, draw_y);
        }
    }
}

fn set_link_timer(bp: &mut Blueprint, idx: u8, timer: u8) {
    let cur = bp.link_map[usize::from(idx)];
    bp.link_map[usize::from(idx)] = (cur & 0xE0) | (timer & 0x1F);
}

fn trigger_gate(bp: &mut Blueprint, room: u8, loc: u8, spec: u8, pptype: u8) -> i8 {
    match pptype {
        UPRESSPLATE => {
            if spec == 0xFF {
                return -1; // jammed open
            }
            if spec >= GMAXVAL {
                bp.set_spec(room, usize::from(loc), GATE_TIMER);
                return -1;
            }
            1 // raise
        }
        RUBBLE => {
            if spec >= GMAXVAL {
                bp.set_spec(room, usize::from(loc), 0xFF);
                return -1;
            }
            2 // raise & jam
        }
        _ => {
            if spec == GMINVAL {
                -1
            } else {
                3 // lower fast
            }
        }
    }
}

fn animate_gate(
    trob: &mut Trob,
    state: &mut u8,
    level_num: u8,
    vis_room: u8,
    audio: &mut AudioQueue,
) {
    let audible = trob.room == vis_room || (level_num == 3 && trob.room == 2);
    if trob.dir >= 3 {
        if trob.dir < MAX_GATE_VEL {
            trob.dir += 1;
        }
        let dec = GATE_VEL[trob.dir as usize];
        if *state <= dec {
            *state = 0;
            trob.dir = -1;
            audio.push(SoundId::GateSlam);
        } else {
            *state -= dec;
        }
        return;
    }

    if *state == 0xFF {
        trob.dir = -1;
        return;
    }

    let delta: i16 = match trob.dir {
        0 => -1,
        1 | 2 => 4,
        _ => 0,
    };
    let next = i16::from(*state) + delta;

    if trob.dir == 0 {
        if next <= i16::from(GMINVAL) {
            *state = GMINVAL;
            trob.dir = -1;
            if audible {
                audio.push(SoundId::GateDown);
            }
        } else {
            *state = next as u8;
            if audible && *state < GMAXVAL && (*state & 3) == 0 {
                audio.push(SoundId::LoweringGate);
            }
        }
    } else if next >= i16::from(GMAXVAL) {
        if trob.dir == 2 {
            *state = 0xFF;
            trob.dir = -1;
            if audible {
                audio.push(SoundId::GateDown);
            }
        } else {
            *state = GATE_TIMER;
            trob.dir = 0; // pause then slowly close
        }
    } else {
        *state = next as u8;
        if audible {
            audio.push(SoundId::GateUp);
        }
    }
}

fn animate_exit(trob: &mut Trob, state: &mut u8, audio: &mut AudioQueue) -> bool {
    if trob.dir >= 3 {
        if trob.dir < MAX_GATE_VEL {
            trob.dir += 1;
        }
        let dec = GATE_VEL[trob.dir as usize];
        if *state <= dec {
            *state = 0;
            trob.dir = -1;
            audio.push(SoundId::GateSlam);
        } else {
            *state -= dec;
        }
        return false;
    }

    audio.push(SoundId::RaisingExit);
    let next = state.saturating_add(EXIT_INC);
    if next >= EMAXVAL {
        *state = EMAXVAL;
        trob.dir = -1;
        audio.push(SoundId::GateDown);
        audio.cue_song(SoundId::ExitOpenMusic, 15);
        return true;
    }
    *state = next;
    false
}

fn animate_spikes(trob: &mut Trob, state: &mut u8) {
    if (*state & 0x80) != 0 {
        if *state == 0xFF {
            trob.dir = -1;
            return;
        }
        *state = state.wrapping_sub(1);
        if (*state & 0x7F) == 0 {
            *state = (SPIKE_EXT + 1) as u8;
        }
        return;
    }

    let cur = *state;
    *state = cur.wrapping_add(1);
    if usize::from(cur) == SPIKE_EXT {
        *state = SPIKE_TIMER;
    } else if usize::from(cur) == 9 {
        *state = 0;
        trob.dir = -1;
    }
}

fn animate_loose(
    bp: &mut Blueprint,
    trob: &mut Trob,
    state: &mut u8,
    level_num: u8,
    is_palace: bool,
) -> Option<FallingFloor> {
    *state = state.wrapping_add(1);
    if (*state & 0x80) != 0 {
        if level_num == 13 {
            return None;
        }
        if *state >= 0x80 + WIGGLE_TIME {
            *state = 0;
            trob.dir = -1;
        }
        return None;
    }

    if *state < LOOSE_TIMER {
        return None;
    }

    // Detach loose floor -> turn into SPACE and spawn FallingFloor MOB
    let space_spec = if is_palace { 1 } else { 0 };
    bp.set_tile(trob.room, usize::from(trob.loc), SPACE, space_spec);
    *state = space_spec;
    trob.dir = -1;

    let col = trob.loc % 10;
    let row = trob.loc / 10;
    Some(FallingFloor {
        room: trob.room,
        x_col: col * 4,
        y: i16::from(ROW_DY[usize::from(row).min(2)]),
        vel: 0,
        row,
    })
}

fn animate_slicer(
    trob: &mut Trob,
    state: &mut u8,
    vis_room: u8,
    kid_row: i16,
    kid_alive: bool,
    audio: &mut AudioQueue,
) {
    let smeared = *state & 0x80;
    let mut frame = (*state & 0x7F).wrapping_add(1);
    if frame > SLICE_TIMER {
        frame = 1;
    }
    *state = smeared | frame;

    if usize::from(frame) == 2 {
        audio.push(SoundId::ChopperSlice);
    }

    let row = i16::from(trob.loc / 10);
    let active_for_kid = trob.room == vis_room && row == kid_row && (kid_alive || smeared != 0);
    if !active_for_kid && usize::from(frame) >= SLICER_RET {
        trob.dir = -1;
    }
}

fn mob_pass_thru(bp: &Blueprint, mob: &mut FallingFloor) {
    mob.row += 1;
    if mob.row < 3 {
        return;
    }
    mob.y -= 192;
    mob.row = 0;
    if mob.room >= 1 && usize::from(mob.room) <= NUM_ROOMS {
        mob.room = bp.room_links[usize::from(mob.room) - 1].down;
    } else {
        mob.room = 0;
    }
}

#[cfg(test)]
mod crush_tests {
    use super::*;
    use crate::physics::KidState;

    fn falling_floor(kid: &KidState) -> MoverState {
        let mut mover = MoverState::new();
        mover.add_mob(FallingFloor {
            room: kid.room,
            x_col: kid.block_x as u8 * 4,
            y: kid.y - 10,
            vel: 12,
            row: kid.block_y as u8,
        });
        mover
    }

    #[test]
    fn airborne_hanging_and_bumped_kid_are_not_crushed() {
        for (action, posn) in [(2, 93), (3, 103), (4, 106), (5, 109), (6, 93)] {
            let mut kid = KidState::default();
            kid.action = action;
            kid.posn = posn;
            kid.y -= 8;
            let mut mover = falling_floor(&kid);
            let mut audio = AudioQueue::new();
            let before = (kid.hp, kid.y, kid.posn, mover.mobs[0]);
            assert!(
                !mover.check_crush_kid(13, &mut kid, &mut audio),
                "action {action}"
            );
            assert_eq!((kid.hp, kid.y, kid.posn, mover.mobs[0]), before);
            assert!(audio.drain_bytes().is_empty());
        }
    }

    #[test]
    fn crouching_survivor_keeps_the_pose_but_a_fatal_hit_still_kills() {
        let mut kid = KidState::default();
        let mut audio = AudioQueue::new();
        kid.jump_seq(crate::anim::seqtable::SEQ_STOOP);
        for _ in 0..3 {
            kid.anim_char(&mut audio);
        }
        assert_eq!((kid.posn, kid.action), (109, 1));
        let crouch = kid.seq_ptr;
        assert!(falling_floor(&kid).check_crush_kid(1, &mut kid, &mut audio));
        assert_eq!((kid.hp, kid.posn, kid.seq_ptr), (2, 109, crouch));
        kid.hp = 1;
        assert!(falling_floor(&kid).check_crush_kid(1, &mut kid, &mut audio));
        assert!(!kid.alive);
        assert_eq!((kid.hp, kid.posn), (0, 185));
    }

    #[test]
    fn running_escapes_except_on_level_13() {
        for (level, posn, action, hit) in [
            (1, 5, 1, false),
            (1, 14, 1, false),
            (13, 5, 1, true),
            (13, 14, 1, true),
            (1, 15, 0, true),
            (1, 48, 7, true),
        ] {
            let mut kid = KidState::default();
            kid.posn = posn;
            kid.action = action;
            let mut mover = falling_floor(&kid);
            assert_eq!(
                mover.check_crush_kid(level, &mut kid, &mut AudioQueue::new()),
                hit
            );
            assert_eq!(kid.hp, if hit { 2 } else { 3 });
        }
    }
}
