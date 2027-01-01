//! Guard AI, Enemy Alert line-of-sight, Per-Room Guard Persistence (`TRANSFERGUARD`/`UPDATEGUARD`),
//! Special Level Events (`BONESRISE`, `MIRAPPEAR`/`CreateShad`, `MOUSERESCUE`, `FinalShad`/`UNHOLY`),
//! Sword Combat (`CHECKSTRIKE`/`CHECKSTAB`/`STABCHAR`), Guard Uniform Colors (`GuardColor`),
//! Impact Stars (`SETUPCOMIX`), and `LEVEL0` Demo Combat (`KidProg`).

use crate::anim::framedef::{FrameDef, SWORD_TAB, get_frame_def};
use crate::anim::seqtable::*;
use crate::audio::{AudioQueue, SoundId};
use crate::demo::DemoPlayback;
use crate::game::character::Direction;
use crate::game::level::{Blueprint, NUM_ROOMS};
use crate::input::InputState;
use crate::objects::MoverState;
use crate::physics::{
    ANGLE, CharacterEdges, FLOOR_Y, KidState, SCRN_LEFT, SCRN_RIGHT, SCRN_WIDTH, add_dir_x,
    barrier_code, block_edge, dir_step, dist_to_eob_from, floor_y_for, frame_base_x,
    frame_screen_x, get_block_xp, is_space, rdblock,
};
use crate::render::bgdata::*;
use crate::render::lists::{DrawLists, MidCmd, MidDrawKind, MidTable};
use crate::video::{ClipRect, HiresOp, ImageTable};

mod collision;

// `AUTO.S` lines 76-96
pub const SWORD_THRES: i16 = 90;
pub const BLOCK_THRES: i16 = 32;
const STRIKE_RANGE1: i16 = 12;
const STRIKE_RANGE2: i16 = 29;
const BLOCK_RANGE1: i16 = 0;
const BLOCK_RANGE2: i16 = 29;
const TOO_CLOSE: i16 = STRIKE_RANGE1;
const TOO_FAR: i16 = STRIKE_RANGE2 + 6;
const OFFGUARD_THRES: i16 = 8;
const RUN_THRES: i16 = 40;
const JUMP_THRES: i16 = 50;
const BLOCK_TIME: u8 = 4;

// `AUTO.S` lines 109-138: Fighter skill tables indexed by `guardprog` (0..12)
const STRIKE_PROB: [u8; 12] = [75, 100, 75, 75, 75, 50, 100, 220, 0, 60, 40, 60];
const RESTRIKE_PROB: [u8; 12] = [0, 0, 0, 5, 5, 175, 20, 10, 0, 255, 255, 150];
const BLOCK_PROB: [u8; 12] = [0, 150, 150, 200, 200, 255, 200, 250, 0, 255, 255, 255];
const IMP_BLOCK_PROB: [u8; 12] = [0, 75, 75, 100, 100, 145, 100, 250, 0, 145, 255, 175];
const ADV_PROB: [u8; 12] = [255, 200, 200, 200, 255, 255, 200, 0, 0, 255, 100, 100];
const REFRAC_TIMER: [u8; 12] = [20, 20, 20, 20, 10, 10, 10, 10, 0, 10, 0, 0];
const SPECIAL_COLOR: [u8; 12] = [0, 0, 0, 1, 0, 1, 1, 0, 0, 0, 0, 1];
const EXTRA_STRENGTH: [u8; 12] = [0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0];

const BASIC_STRENGTH: [u8; 15] = [4, 3, 3, 3, 3, 4, 5, 4, 4, 5, 5, 5, 4, 6, 4];
const BASIC_COLOR: [u8; 15] = [1, 0, 0, 0, 1, 1, 1, 0, 0, 0, 1, 1, 0, 0, 0];

/// `MISC.S` line 774 (`chset`): selects which `IMG.CHTAB4.*` sprite table is used for guards per level.
pub fn level_guard_table_name(level_num: u8) -> &'static str {
    match level_num {
        3 => "IMG.CHTAB4.SKEL",
        6 => "IMG.CHTAB4.FAT",
        12 => "IMG.CHTAB4.SHAD",
        13 | 14 => "IMG.CHTAB4.VIZ",
        _ => "IMG.CHTAB4.GD",
    }
}

/// The byte-wide GRAFIX.S RND stream shared by combat, room objects and ceilings.
#[derive(Debug, Clone, Default)]
pub struct Rng(u8);

impl Rng {
    pub fn next_u8(&mut self) -> u8 {
        self.0 = self.0.wrapping_mul(5).wrapping_add(23);
        self.0
    }
}

/// Persisted per-room guard snapshot (`UPDATEGUARD` in `AUTO.S:1343-1389`).
#[derive(Debug, Clone, Copy)]
pub struct SavedGuard {
    pub char_id: u8,
    pub x: i16,
    pub block_y: i16,
    pub face: Direction,
    pub prog: u8,
    pub alive: bool,
    pub posn: u8,
    pub guard_color: bool,
}

/// Active room Guard / Shadow / Skeleton / Mouse state (`Shad*` variables in `GAMEEQ.S` / `AUTO.S`).
#[derive(Debug, Clone)]
pub struct GuardState {
    pub active: bool,
    pub char_id: u8, // 1 = Shadow, 2 = Guard, 3 = Vizier, 4 = Skeleton, 24 = Mouse
    pub room: u8,
    pub x: i16,
    pub y: i16,
    pub block_x: i16,
    pub block_y: i16,
    pub vel_x: i16,
    pub vel_y: i16,
    pub face: Direction,
    pub posn: u8,
    pub seq_ptr: u16,
    pub action: u8,
    pub sword: u8, // 0 = alert, 2 = en garde
    pub alive: bool,
    pub hp: u8,
    pub prog: u8,
    pub guard_color: bool, // `GuardColor`: true = NTSC +1px shifted (red/blue swap)
    pub refract: u8,
    pub just_blocked: u8,
    pub gd_timer: u8,
    pub alert_heard: bool, // `alertguard`: pending until AUTO.S Alert reads it
    pub hit_star_ticks: u8,
    pub frame: FrameDef,
    pub fchar_x: i16,
    pub fchar_y: i16,

    /// Persisted guard state per room (`UPDATEGUARD`, `AUTO.S:1343`) + permanently removed rooms.
    pub saved_rooms: [Option<SavedGuard>; NUM_ROOMS],
    pub removed_rooms: [bool; NUM_ROOMS],

    // Level-specific special event state (`AUTO.S`, `MISC.S`, `TOPCTRL.S`)
    pub skel_risen: bool,
    pub mirror_appeared: bool,
    pub mirror_split_done: bool,
    pub shadow_action: u8,
    shadow_playback: DemoPlayback,
    pub shadow_dropped_lv12: bool,
    pub merged: bool,
    /// `mergetimer` (`TOPCTRL.S:1652-1659`): `0` = not merged, `42..=1` = EOR flicker, `-1` = phantom bridge active!
    pub merge_timer: i16,
    pub merge_flash_ticks: u8,
    pub mouse_ticks: u16,
    pub mouse_rescued: bool,
    /// Set by a lethal hit or fall, consumed after combat before the room cut.
    pending_vizier_defeat: bool,
    pub vizier_killed: bool,
    pub demo_guard_killed: bool,
}

impl Default for GuardState {
    fn default() -> Self {
        Self {
            active: false,
            char_id: 2,
            room: 0,
            x: 0,
            y: FLOOR_Y[1],
            block_x: 0,
            block_y: 0,
            vel_x: 0,
            vel_y: 0,
            face: Direction::Left,
            posn: 166,
            seq_ptr: seq_entrypoint(SEQ_ALERTSTAND).unwrap_or(0),
            action: 1,
            sword: 0,
            alive: false,
            hp: 0,
            prog: 0,
            guard_color: false,
            refract: 0,
            just_blocked: 0,
            gd_timer: 0,
            alert_heard: false,
            hit_star_ticks: 0,
            frame: get_frame_def(2, 166),
            fchar_x: 0,
            fchar_y: FLOOR_Y[1],
            saved_rooms: [None; NUM_ROOMS],
            removed_rooms: [false; NUM_ROOMS],
            skel_risen: false,
            mirror_appeared: false,
            mirror_split_done: false,
            shadow_action: 0,
            shadow_playback: DemoPlayback::default(),
            shadow_dropped_lv12: false,
            merged: false,
            merge_timer: 0,
            merge_flash_ticks: 0,
            mouse_ticks: 0,
            mouse_rescued: false,
            pending_vizier_defeat: false,
            vizier_killed: false,
            demo_guard_killed: false,
        }
    }
}

impl GuardState {
    pub fn reset_level(&mut self) {
        *self = Self::default();
    }

    /// True once `mergetimer` has finished counting down (`mergetimer < 0`) so Level 12 phantom bridge works.
    pub const fn phantom_bridge_active(&self) -> bool {
        self.merged && self.merge_timer < 0
    }

    /// True during the 42-tick EOR flicker right after Level 12 Shadow merge (`GAMEBG.S:397-401`).
    pub const fn kid_eor_flicker(&self) -> bool {
        self.merge_timer > 0 && (self.merge_timer & 1) == 1
    }

    /// Spawns a special opponent (`Shadow`, `Skeleton`, or `Mouse`) for level-specific events.
    #[allow(clippy::too_many_arguments)]
    pub fn spawn_special(
        &mut self,
        char_id: u8,
        room: u8,
        x: i16,
        y: i16,
        block_y: i16,
        face: Direction,
        seq_id: u8,
        hp: u8,
        prog: u8,
    ) {
        self.active = true;
        self.char_id = char_id;
        self.room = room;
        self.x = x;
        self.y = y;
        self.block_y = block_y;
        self.vel_x = 0;
        self.vel_y = 0;
        self.face = face;
        self.alive = true;
        self.hp = hp;
        self.prog = prog;
        self.guard_color = false;
        self.sword = if char_id == 4 { 2 } else { 0 };
        self.refract = 0;
        self.just_blocked = 0;
        self.gd_timer = 0;
        self.alert_heard = false;
        self.hit_star_ticks = 0;
        self.action = 1;
        self.shadow_action = 0;
        self.shadow_playback = DemoPlayback::default();
        self.jump_seq(seq_id);
        let mut dummy = AudioQueue::new();
        self.anim_char(&mut dummy);
        self.setup_char();
        self.reread_blocks();
    }

    /// `CUTCHECK` Guard Transfer / Persistence (`AUTO.S:1250-1389`):
    /// Either carries a live en-garde guard near the cut edge into `new_room` (`transferguard`),
    /// or saves the guard's state into `old_room` (`updateguard`) and spawns/restores `new_room`.
    pub fn on_room_cut(
        &mut self,
        bp: &Blueprint,
        level_num: u8,
        old_room: u8,
        new_room: u8,
        cut_dir: Option<u8>,
    ) {
        if self.active && self.room == old_room && self.char_id != 1 && self.char_id != 24 {
            let new_has_live = self.room_has_live_guard(bp, new_room);
            let should_transfer = self.alive
                && self.sword == 2
                && !new_has_live
                && cut_dir.is_some_and(|d| match d {
                    0 => self.x < SCRN_LEFT + 33,
                    1 => self.x >= SCRN_WIDTH + 25,
                    2 => self.block_y < 0,
                    3 => self.block_y >= 3,
                    _ => false,
                });

            if should_transfer {
                let d = cut_dir.unwrap();
                if old_room >= 1 && usize::from(old_room) <= NUM_ROOMS {
                    self.removed_rooms[usize::from(old_room) - 1] = true;
                    self.saved_rooms[usize::from(old_room) - 1] = None;
                }
                if new_room >= 1 && usize::from(new_room) <= NUM_ROOMS {
                    self.removed_rooms[usize::from(new_room) - 1] = true;
                    self.saved_rooms[usize::from(new_room) - 1] = None;
                }
                self.room = new_room;
                match d {
                    0 => self.x += SCRN_WIDTH,
                    1 => self.x -= SCRN_WIDTH,
                    2 => {
                        self.block_y += 3;
                        self.y += 189;
                    }
                    _ => {
                        self.block_y -= 3;
                        self.y -= 189;
                    }
                }
                self.setup_char();
                self.reread_blocks();
                return;
            }

            // UPDATEGUARD saves location and death state. Only a pursuing guard keeps HP.
            self.save_current_to_room(old_room);
        }

        self.spawn_for_room(bp, level_num, new_room);
    }

    fn room_has_live_guard(&self, bp: &Blueprint, room: u8) -> bool {
        if room == 0 || usize::from(room) > NUM_ROOMS {
            return false;
        }
        let idx = usize::from(room) - 1;
        if let Some(saved) = self.saved_rooms[idx] {
            return saved.alive;
        }
        !self.removed_rooms[idx] && bp.gd_start_block[idx] < 30
    }

    fn save_current_to_room(&mut self, room: u8) {
        if room == 0 || usize::from(room) > NUM_ROOMS {
            return;
        }
        let idx = usize::from(room) - 1;
        self.saved_rooms[idx] = Some(SavedGuard {
            char_id: self.char_id,
            x: self.x,
            block_y: self.block_y.clamp(0, 2),
            face: self.face,
            prog: self.prog,
            alive: self.alive,
            posn: self.posn,
            guard_color: self.guard_color,
        });
    }

    /// `ADDGUARD` (`AUTO.S` line 1750): restores saved room guard, spawns hard-wired level
    /// shadowman appearances (Lv5 Thief, Lv6 Plunge, Lv12 Final Shadow), or spawns from `Blueprint`.
    pub fn spawn_for_room(&mut self, bp: &Blueprint, level_num: u8, room: u8) {
        if room == 0 || usize::from(room) > NUM_ROOMS {
            self.active = false;
            return;
        }

        // Level 12 Room 15 (`AUTO.S:1756`): Shadow drops from ceiling once sword is gone
        if level_num == 12 {
            if self.merged || self.shadow_dropped_lv12 || room != 15 {
                self.active = false;
                return;
            }
            let sw = rdblock(bp, 15, 1, 0);
            if sw.obj_id != SWORD {
                self.shadow_dropped_lv12 = true;
                self.spawn_special(1, 15, 0x51, 16, 0, Direction::Right, SEQ_STEPFALL, 4, 3);
            } else {
                self.active = false;
            }
            return;
        }

        // Level 6 Room 1 (`AUTO.S:1783`): Shadow stands by pressure plate waiting to plunge Kid
        if level_num == 6 && room == 1 {
            self.spawn_special(1, 1, 0x51, 0x76, 1, Direction::Right, SEQ_STAND, 4, 3);
            return;
        }

        // Level 5 Room 24 (`AUTO.S:1808`): Shadow steals potion when gate opens
        if level_num == 5 && room == 24 {
            let fl = rdblock(bp, 24, 3, 0);
            if fl.obj_id == FLASK {
                self.spawn_special(1, 24, 0x37, 0x37, 0, Direction::Right, SEQ_STAND, 4, 3);
            } else {
                self.active = false;
            }
            return;
        }

        let r_idx = usize::from(room) - 1;
        // AUTO.S:1905,1923-1928,1941-1949 calls getgdstrength before loading
        // this room's program. Empty rooms leave the previous program intact.
        let lvl_i = usize::from(level_num).min(14);
        let strength = BASIC_STRENGTH[lvl_i] + EXTRA_STRENGTH[usize::from(self.prog.min(11))];

        // 1. Check persisted `UPDATEGUARD` slot first (preserves moved guards, corpses, and Lv3 Room 3 Skeleton!)
        if let Some(saved) = self.saved_rooms[r_idx] {
            self.active = true;
            self.char_id = saved.char_id;
            self.room = room;
            self.x = saved.x;
            self.block_y = saved.block_y;
            self.y = floor_y_for(saved.block_y);
            self.vel_x = 0;
            self.vel_y = 0;
            self.face = saved.face;
            self.alive = saved.alive;
            self.hp = if saved.alive { strength } else { 0 };
            self.prog = saved.prog;
            self.guard_color = saved.guard_color;
            self.refract = 0;
            self.just_blocked = 0;
            self.gd_timer = 0;
            self.alert_heard = false;
            self.hit_star_ticks = 0;
            self.action = 1;
            if saved.alive {
                self.sword = if saved.char_id == 4 { 2 } else { 0 };
                self.jump_seq(if saved.char_id == 4 {
                    SEQ_LANDENGARDE
                } else {
                    SEQ_GOALERTSTAND
                });
                let mut dummy = AudioQueue::new();
                self.anim_char(&mut dummy);
            } else {
                self.sword = 0;
                self.posn = saved.posn;
                self.frame = get_frame_def(saved.char_id, saved.posn);
                self.jump_seq(match saved.posn {
                    177 => SEQ_IMPALE,
                    178 => SEQ_HALVE,
                    _ => SEQ_DROPDEAD,
                });
            }
            self.setup_char();
            self.reread_blocks();
            return;
        }

        let blk = bp.gd_start_block[r_idx];
        if blk >= 30 || self.removed_rooms[r_idx] {
            self.active = false;
            self.alive = false;
            self.hp = 0;
            self.room = 0;
            return;
        }

        let bx = i16::from(blk % 10);
        let by = i16::from(blk / 10);
        let raw_face = bp.gd_start_face[r_idx];
        let face = if (raw_face & 0x80) != 0 {
            Direction::Left
        } else {
            Direction::Right
        };
        let prog = match bp.gd_start_prog[r_idx] {
            program @ 0..=11 => program,
            _ => 3, // ADDGUARD default for invalid program numbers
        };

        self.active = true;
        self.char_id = match level_num {
            3 => 4,  // Skeleton
            13 => 3, // Vizier
            _ => 2,  // Guard
        };
        self.room = room;
        self.block_x = bx;
        self.block_y = by;
        self.x = block_edge(bx) + ANGLE + 7;
        self.y = floor_y_for(by);
        self.vel_x = 0;
        self.vel_y = 0;
        self.face = face;
        self.alive = true;
        self.hp = strength;
        self.prog = prog;
        // `AUTO.S:1930-1934`: GuardColor = basiccolor[level] ^ specialcolor[guardprog]
        self.guard_color = (BASIC_COLOR[lvl_i] ^ SPECIAL_COLOR[usize::from(prog)]) != 0;
        self.sword = if self.char_id == 4 { 2 } else { 0 };
        self.refract = 0;
        self.just_blocked = 0;
        self.gd_timer = 0;
        self.alert_heard = false;
        self.hit_star_ticks = 0;
        self.action = 1;
        self.jump_seq(if self.char_id == 4 {
            SEQ_GUARDENGARDE
        } else {
            SEQ_GOALERTSTAND
        });
        let mut dummy = AudioQueue::new();
        self.anim_char(&mut dummy);
        self.setup_char();
        self.reread_blocks();
    }

    pub fn jump_seq(&mut self, seq_id: u8) {
        if let Some(off) = seq_entrypoint(seq_id) {
            self.seq_ptr = off;
        }
    }

    fn read_seq_byte(&mut self) -> u8 {
        let idx = usize::from(self.seq_ptr);
        if idx < SEQ_BYTES.len() {
            self.seq_ptr += 1;
            SEQ_BYTES[idx]
        } else {
            166
        }
    }

    pub fn anim_char(&mut self, audio: &mut AudioQueue) {
        for _ in 0..32 {
            let op = self.read_seq_byte();
            match op {
                OP_CHX => {
                    let dx = self.read_seq_byte() as i8;
                    self.x = add_dir_x(self.x, self.face, i16::from(dx));
                }
                OP_CHY => {
                    let dy = self.read_seq_byte() as i8;
                    self.y += i16::from(dy);
                }
                OP_ABOUTFACE => {
                    self.face = match self.face {
                        Direction::Left => Direction::Right,
                        Direction::Right => Direction::Left,
                    };
                }
                OP_GOTO => {
                    let lo = self.read_seq_byte();
                    let hi = self.read_seq_byte();
                    self.seq_ptr = u16::from_le_bytes([lo, hi]);
                }
                OP_UP => self.block_y -= 1,
                OP_DOWN => self.block_y += 1,
                OP_ACT => self.action = self.read_seq_byte(),
                OP_SETFALL => {
                    self.vel_x = i16::from(self.read_seq_byte() as i8);
                    self.vel_y = i16::from(self.read_seq_byte() as i8);
                }
                OP_IFWTLESS => {
                    let _ = self.read_seq_byte();
                    let _ = self.read_seq_byte();
                }
                OP_DIE | OP_JARU | OP_JARD | OP_NEXTLEVEL => {}
                OP_EFFECT => {
                    let _ = self.read_seq_byte();
                }
                OP_TAP => {
                    self.alert_heard |= crate::anim::apply_tap(self.read_seq_byte(), audio);
                }
                frame_id => {
                    self.posn = frame_id;
                    self.frame = get_frame_def(self.char_id, frame_id);
                    return;
                }
            }
        }
    }

    pub fn base_x(&self) -> i16 {
        frame_base_x(self.x, self.face, self.frame)
    }

    pub fn reread_blocks(&mut self) {
        self.frame = get_frame_def(self.char_id, self.posn);
        self.block_x = get_block_xp(self.base_x());
    }

    pub fn setup_char(&mut self) {
        self.frame = get_frame_def(self.char_id, self.posn);
        self.fchar_x = frame_screen_x(self.x, self.face, self.frame);
        self.fchar_y = self.y + i16::from(self.frame.dy);
    }

    /// Forward signed distance from Guard to Kid (`GETOPDIST`, `CTRLSUBS.S:2050-2102`).
    pub fn dist_to_kid(&self, kid: &KidState) -> i16 {
        if !self.active || self.room != kid.room {
            return 127;
        }
        self.face.opponent_distance(self.x, kid.x, kid.face)
    }

    /// Checks and triggers level-specific special events (`BONESRISE`, `MIRAPPEAR`/`CreateShad`,
    /// `MOUSERESCUE`, Level 12 `mergetimer` & sword drop).
    pub fn tick_special_events(
        &mut self,
        bp: &mut Blueprint,
        level_num: u8,
        kid: &mut KidState,
        mover: &MoverState,
        audio: &mut AudioQueue,
    ) {
        if self.merge_flash_ticks > 0 {
            self.merge_flash_ticks -= 1;
        }
        if self.hit_star_ticks > 0 {
            self.hit_star_ticks -= 1;
        }

        // `TOPCTRL.S:1652-1659`: `mergetimer` counts 42 -> 1 -> -1 (activating Level 12 phantom bridge!)
        if self.merge_timer > 0 {
            self.merge_timer -= 1;
            if self.merge_timer == 0 {
                self.merge_timer = -1;
            }
        }

        // 1. Level 3 `BONESRISE` (`MISC.S:595`): Skeleton rises from bones at Room 1 (5,1)
        if level_num == 3
            && !self.active
            && !self.skel_risen
            && kid.room == 1
            && mover.exit_open
            && (kid.block_x == 2 || kid.block_x == 3)
        {
            let hit = rdblock(bp, 1, 5, 1);
            if hit.obj_id == BONES {
                bp.set_tile(1, 15, FLOOR, 0);
                let sx = block_edge(5) + ANGLE + 7;
                let sy = floor_y_for(1);
                self.spawn_special(4, 1, sx, sy, 1, Direction::Left, SEQ_ARISE, 3, 2);
                self.skel_risen = true;
                audio.push(SoundId::SkelAlive);
            }
        }

        // 2. Level 4 `MIRAPPEAR` (`SUBS.S:1743`) & `CreateShad` (`MISC.S:563-582`) on mirror smash!
        if level_num == 4 {
            if mover.exit_open && !self.mirror_appeared {
                bp.set_tile(4, 4, MIRROR, 0);
                self.mirror_appeared = true;
            }
            if kid.smashed_mirror && !self.mirror_split_done {
                let mir_x = block_edge(4) + ANGLE + 10;
                self.spawn_special(
                    1,
                    4,
                    mir_x - 2,
                    kid.y,
                    0,
                    Direction::Left,
                    SEQ_STARTRUN,
                    kid.max_hp,
                    3,
                );
                kid.hp = 1;
                self.mirror_split_done = true;
            }
        }

        // 3. Level 8 `MOUSERESCUE` (`TOPCTRL.S:1664`, `MISC.S:352`): Mouse runs in on Room 16
        if level_num == 8 && kid.room == 16 && mover.exit_open && !self.mouse_rescued {
            self.mouse_ticks = self.mouse_ticks.saturating_add(1);
            if self.mouse_ticks >= 150 {
                self.spawn_special(
                    24,
                    16,
                    200,
                    floor_y_for(0),
                    0,
                    Direction::Left,
                    SEQ_MSCURRY,
                    1,
                    0,
                );
                self.mouse_rescued = true;
                audio.push(SoundId::Footstep);
            }
        }

        // 4. Level 12: if Kid picked up sword in Room 15 and Shadow hasn't spawned yet
        if level_num == 12
            && !self.merged
            && !self.shadow_dropped_lv12
            && !self.active
            && kid.room == 15
        {
            let sw = rdblock(bp, 15, 1, 0);
            if sw.obj_id != SWORD {
                self.shadow_dropped_lv12 = true;
                self.spawn_special(1, 15, 0x51, 16, 0, Direction::Right, SEQ_STEPFALL, 4, 3);
            }
        }
    }

    /// SUBS.S DEADENEMY requests the time display exactly once on a killing blow.
    pub(crate) fn finish_vizier_defeat(
        &mut self,
        bp: &mut Blueprint,
        mover: &mut MoverState,
        audio: &mut AudioQueue,
    ) -> bool {
        if !core::mem::take(&mut self.pending_vizier_defeat) {
            return false;
        }
        self.vizier_killed = true;
        mover.exit_open = true;
        self.alert_heard |= mover.push_pp(bp, 24, 0, audio);
        self.merge_flash_ticks = 10;
        audio.cue_song(SoundId::UpstairsMusic, 25);
        true
    }

    /// `UNHOLY` (`MISC.S:450-473`): on Level 12, if either Kid or Shadow dies, the other dies too!
    pub fn check_unholy(&mut self, level_num: u8, kid: &mut KidState, audio: &mut AudioQueue) {
        if level_num != 12 || !self.active || self.char_id != 1 || self.merged {
            return;
        }
        if kid.alive && !self.alive {
            kid.hp = 0;
            kid.alive = false;
            kid.inverted = false;
            kid.sword_drawn = 0;
            kid.flash_rgb = Some([255, 255, 255]);
            kid.flash_ticks = 5;
            kid.jump_seq(SEQ_DROPDEAD);
            kid.anim_char(audio);
            audio.push(SoundId::Splat);
        } else if !kid.alive && self.alive {
            self.hp = 0;
            self.alive = false;
            self.sword = 0;
            self.merge_flash_ticks = 5;
            self.jump_seq(SEQ_DROPDEAD);
            self.anim_char(audio);
            audio.push(SoundId::Splat);
        }
    }

    /// One Guard / Shadow / Skeleton / Mouse AI & physics tick (`DoShad` + `AUTOCTRL`).
    #[allow(clippy::too_many_arguments)]
    pub fn tick(
        &mut self,
        bp: &mut Blueprint,
        level_num: u8,
        kid: &mut KidState,
        enemy_alert: u8,
        mover: &mut MoverState,
        rng: &mut Rng,
        audio: &mut AudioQueue,
    ) {
        self.tick_with_tables(bp, level_num, kid, enemy_alert, mover, rng, &[], audio);
    }

    /// Returns the frame left by DoShad for CHECKSTAB's call to GETDIST.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn tick_with_tables(
        &mut self,
        bp: &mut Blueprint,
        level_num: u8,
        kid: &mut KidState,
        enemy_alert: u8,
        mover: &mut MoverState,
        rng: &mut Rng,
        ch_tables: &[Option<&ImageTable>],
        audio: &mut AudioQueue,
    ) -> FrameDef {
        if !self.active || self.room != kid.room {
            return self.frame;
        }
        self.reread_blocks();

        if self.just_blocked > 0 {
            self.just_blocked -= 1;
        }
        if self.gd_timer > 0 {
            self.gd_timer -= 1;
        }
        if self.refract > 0 {
            self.refract -= 1;
        }

        // Special non-combatant & scripted characters (`AUTO.S:178-436`)
        if self.char_id == 24 {
            // Mouse (`MouseProg`, `AUTO.S:198`)
            if self.action != 0 && self.x < 166 {
                self.jump_seq(SEQ_MLEAVE);
            } else if self.action == 0 && self.x >= 200 {
                self.active = false;
                return self.frame;
            }
        } else if self.char_id == 1 {
            // Shadow (`ShadowProg`, `AUTO.S:226`)
            if self.run_shadow_ai(
                bp,
                level_num,
                kid,
                enemy_alert,
                mover,
                rng,
                ch_tables,
                audio,
            ) {
                return self.frame;
            }
        } else if !self.alive {
            if matches!(self.posn, 15 | 166 | 158 | 170 | 171) {
                self.jump_seq(SEQ_DROPDEAD);
            }
        } else {
            if self.char_id == 4 && self.posn != 166 && self.posn >= 150 {
                self.sword = 2;
            }
            let wait_for_song = level_num == 13 && audio.song_pending();
            self.run_ai(bp, kid, enemy_alert, rng, wait_for_song);
        }

        // ANIMCHAR changes CharPosn. The original only reloads Fdx/Fcheck
        // on reaching SETUPCHAR inside the visible range (TOPCTRL.S:707–730).
        let before_animation = self.frame;
        self.anim_char(audio);

        // TOPCTRL.S:719–738 skips the environment checks offscreen. Gravity
        // precedes GETEDGES, and ENEMYCOLL can move the feet before CHECKFLOOR.
        let loaded_frame = if (SCRN_LEFT - 14..SCRN_RIGHT + 14).contains(&self.x) {
            self.check_environment(bp, level_num, kid, mover, ch_tables, audio)
        } else {
            before_animation
        };
        self.setup_char();

        self.cut_guard(level_num, audio);
        loaded_frame
    }

    fn check_environment(
        &mut self,
        bp: &mut Blueprint,
        level_num: u8,
        kid: &mut KidState,
        mover: &mut MoverState,
        ch_tables: &[Option<&ImageTable>],
        audio: &mut AudioQueue,
    ) -> FrameDef {
        if self.action == 4 {
            self.vel_y = (self.vel_y + 3).min(33);
            self.y += self.vel_y;
            self.x = add_dir_x(self.x, self.face, self.vel_x);
        }
        self.setup_char();
        self.reread_blocks();
        let edges = CharacterEdges::new(self.frame, self.fchar_x, self.face, ch_tables);
        self.check_back_collision(bp, &edges, audio);
        // HITFLR animates a landing without reloading frame data. STARTFALL
        // explicitly calls REREADBLOCKS (CTRL.S:236–240,424–427).
        let mut loaded_frame = self.frame;

        if self.action == 4 {
            let fy = floor_y_for(self.block_y);
            if self.y >= fy {
                let under = rdblock(bp, self.room, self.block_x, self.block_y);
                if !is_space(under.obj_id) {
                    self.y = fy;
                    let lethal = self.vel_y >= 22 && self.char_id != 1 && self.char_id != 4;
                    self.vel_y = 0;
                    self.vel_x = 0;
                    // CTRL.S:146–167 tests spikes before a fatal midair wound.
                    if under.obj_id == SPIKES && MoverState::get_spikes_status(under.spec) != 0 {
                        let loc = (under.by * 10 + under.bx) as u8;
                        mover.jam_spikes(bp, under.room, loc);
                        if self.alive {
                            self.kill(level_num, audio);
                        }
                        self.jump_seq(SEQ_IMPALE);
                        audio.push(SoundId::Impaled);
                    } else if !self.alive || lethal {
                        if self.alive {
                            self.kill(level_num, audio);
                        } else {
                            audio.push(SoundId::Splat);
                        }
                        self.jump_seq(SEQ_HARDLAND);
                    } else if self.char_id == 1 {
                        self.jump_seq(SEQ_SOFTLAND);
                    } else {
                        self.sword = 2;
                        self.jump_seq(SEQ_LANDENGARDE);
                    }
                    self.anim_char(audio);
                } else {
                    self.block_y += 1;
                }
            }
        } else if self.char_id == 24 || self.frame.has_floor_check() {
            let under = rdblock(bp, self.room, self.block_x, self.block_y);
            if is_space(under.obj_id) && self.char_id != 24 {
                self.start_fall(kid, audio);
                loaded_frame = self.frame;
            } else if matches!(under.obj_id, PRESSPLATE | UPRESSPLATE | LOOSE)
                && matches!(self.action, 0 | 1 | 5 | 7)
            {
                // DoShad checks the floor after deciding this tick's move.
                self.alert_heard |= mover.press_tile(bp, under, self.alive, audio);
            } else if under.obj_id == SPIKES && self.alive && self.char_id != 24 {
                let loc = (under.by * 10 + under.bx) as u8;
                mover.trig_spikes(bp, under.room, loc, audio);
                if MoverState::get_spikes_status(under.spec) >= 2 && self.posn != 166 {
                    mover.jam_spikes(bp, under.room, loc);
                    self.kill(level_num, audio);
                    self.jump_seq(SEQ_IMPALE);
                    audio.push(SoundId::Impaled);
                    self.anim_char(audio);
                }
            }
        }

        self.check_slicer(bp, level_num, &edges, audio);
        loaded_frame
    }

    // `CUTGUARD` (`AUTO.S:1397-1458`): handle guard falling off bottom edge (`y >= 215`)
    fn cut_guard(&mut self, level_num: u8, audio: &mut AudioQueue) {
        if self.y < 215 {
            return;
        }
        if self.char_id == 4 && self.room == 1 {
            // The skeleton survives the fall from room 1 to room 3.
            audio.push(SoundId::Splat);
            self.saved_rooms[2] = Some(SavedGuard {
                char_id: 4,
                x: 0x85,
                block_y: 1,
                face: Direction::Right,
                prog: self.prog,
                alive: true,
                posn: 158,
                guard_color: false,
            });
        } else if self.char_id != 1 {
            if self.alive {
                self.kill(level_num, audio);
            }
            if self.room >= 1 && usize::from(self.room) <= NUM_ROOMS {
                self.removed_rooms[usize::from(self.room) - 1] = true;
                self.saved_rooms[usize::from(self.room) - 1] = None;
            }
        }
        self.active = false;
    }

    /// `ShadowProg` (`AUTO.S:226-428`): level-specific Shadow behavior on Lv4, Lv5, Lv6, Lv12.
    /// Returns `true` if Shadow vanished/merged this tick.
    #[allow(clippy::too_many_arguments)]
    fn run_shadow_ai(
        &mut self,
        bp: &mut Blueprint,
        level_num: u8,
        kid: &mut KidState,
        enemy_alert: u8,
        mover: &mut MoverState,
        rng: &mut Rng,
        ch_tables: &[Option<&ImageTable>],
        audio: &mut AudioQueue,
    ) -> bool {
        match level_num {
            4 => {
                // `ShadLevel4` (`AUTO.S:308`): sprint offscreen left after jumping out of mirror
                if self.x < 68 {
                    self.active = false;
                    return true;
                }
                if self.posn == 15 {
                    self.jump_seq(SEQ_STARTRUN);
                }
            }
            5 if self.room == 24 => {
                // Shad5 (AUTO.S:281–303) checks the gate only before playback.
                if !self.shadow_playback.active {
                    if rdblock(bp, 24, 1, 0).spec < 20 {
                        return false;
                    }
                    self.shadow_playback.start();
                }
                let input = self.shadow_playback.next_shadow_input(self.face);
                if self.x < 15 {
                    self.active = false;
                    return true;
                }
                KidState::control_thief(self, input, bp, ch_tables, audio);
            }
            6 => {
                // `ShadLevel6` (`AUTO.S:250`): step on pressure plate when Kid leaps chasm (`posn == 43 && x < 0x80`)
                if self.shadow_action == 0 && kid.posn == 43 && kid.x < 0x80 {
                    self.shadow_action = 1;
                    self.alert_heard |= mover.push_pp(bp, 1, 10, audio);
                    self.jump_seq(SEQ_STEPFWD1);
                }
            }
            12 => {
                // `FinalShad` (`AUTO.S:321-428`): hold at ceiling until Kid reaches x < 150, fight or merge!
                if !self.alive || !kid.alive {
                    return false;
                }
                if self.room == 15 && self.shadow_action == 0 {
                    if kid.x >= 150 {
                        self.y = 16;
                        self.vel_y = 0;
                        return false;
                    }
                    self.shadow_action = 1;
                }
                let dist = self.dist_to_kid(kid);
                if self.sword >= 2 {
                    // FinalShad enters EnGarde before the action check, too
                    // (AUTO.S:374–381). Only lowering the sword needs to wait.
                    if kid.offguard && self.refract == 0 {
                        if self.action < 2 {
                            self.sword = 0;
                            self.jump_seq(SEQ_RESHEATHE);
                        }
                        return false;
                    }
                    self.run_ai(bp, kid, enemy_alert, rng, false);
                } else if matches!(self.action, 4 | 5) {
                    return false;
                } else if kid.sword_drawn >= 2 || !kid.offguard {
                    if enemy_alert >= 2 && dist < SWORD_THRES && self.posn == 15 {
                        self.sword = 2;
                        self.jump_seq(SEQ_ENGARDE);
                    } else if dist < 0 && self.posn == 15 {
                        self.jump_seq(SEQ_TURN);
                    }
                } else {
                    // Peaceful face-to-face approach (`:face` / `:merge`, `AUTO.S:385-426`)
                    if dist < 0 {
                        // SAVEKID transfers the moving Shadow's pose, preserving the
                        // player's inventory, input and level-specific state.
                        kid.room = self.room;
                        kid.x = self.x;
                        kid.y = self.y;
                        kid.block_y = self.block_y;
                        kid.face = self.face;
                        kid.action = self.action;
                        kid.vel_x = self.vel_x;
                        kid.vel_y = self.vel_y;
                        kid.sword_drawn = self.sword;
                        kid.posn = self.posn;
                        kid.seq_ptr = self.seq_ptr;
                        kid.setup_char();
                        kid.reread_blocks();
                        kid.reset_cd_buffers();
                        self.merged = true;
                        self.merge_timer = 42;
                        self.active = false;
                        self.merge_flash_ticks = 10;
                        kid.max_hp = (kid.max_hp + 1).min(10);
                        kid.hp = kid.max_hp;
                        audio.cue_song(SoundId::RejoinMusic, 85);
                        return true;
                    }
                    if enemy_alert >= 2 && matches!(kid.posn, 3..=14 | 127..=132) && self.posn == 15
                    {
                        self.jump_seq(SEQ_STEPFWD1);
                    }
                }
            }
            _ => {}
        }
        false
    }

    pub fn kill(&mut self, level_num: u8, audio: &mut AudioQueue) {
        // A room cut can remove the defeated guard before the next event tick.
        // An empty room or a restored corpse must never count as a new defeat.
        if level_num == 13 && self.char_id == 3 && self.active && self.alive && !self.vizier_killed
        {
            self.pending_vizier_defeat = true;
        }
        self.hp = 0;
        self.alive = false;
        self.sword = 0;
        audio.push(SoundId::Splat);
        if level_num == 0 {
            self.demo_guard_killed = true;
        } else if level_num != 13 && self.char_id != 1 {
            // SUBS.S DEADENEMY. The Vizier has a separate victory cue.
            audio.cue_song(SoundId::GuardDefeatMusic, 25);
        }
    }

    // AUTO.S:743–763 branches to MaybeAdvance before testing refract.
    fn maybe_advance(&self, prog: usize, rng: &mut Rng) -> bool {
        (prog == 0 || self.gd_timer == 0) && rng.next_u8() < ADV_PROB[prog]
    }

    // AUTO.S GenFight runs MaybeBlock and MaybeStrike independently.
    // KidProg and GuardProg share the cooldowns and use their own skill tables.
    fn duel_input(&self, prog: usize, pose: u8, opponent: u8, rng: &mut Rng) -> InputState {
        let mut bits = 0;
        let block = if self.just_blocked > 0 {
            IMP_BLOCK_PROB[prog]
        } else {
            BLOCK_PROB[prog]
        };
        if matches!(opponent, 152 | 153 | 162) && rng.next_u8() < block {
            bits |= InputState::UP;
        }
        let strike = if matches!(pose, 150 | 161) {
            RESTRIKE_PROB[prog]
        } else {
            STRIKE_PROB[prog]
        };
        if self.refract == 0 && !matches!(opponent, 151 | 169) && rng.next_u8() < strike {
            bits |= InputState::ACTION;
        }
        InputState::from_bits(bits)
    }

    fn start_fall(&mut self, kid: &mut KidState, audio: &mut AudioQueue) {
        // CHECKFLOOR does not restart a fall during the airborne frames.
        let grounded = matches!(self.action, 0 | 1 | 7)
            || (self.action == 5 && matches!(self.posn, 109 | 185));
        if !grounded {
            return;
        }
        self.sword = 0;
        self.block_y += 1;
        // CTRL.S:407–421 uses the sign of the facing-relative step velocity.
        let seq = if !(150..180).contains(&self.posn) {
            SEQ_STEPFALL
        } else if self.char_id == 1 {
            kid.dropped_out = true;
            SEQ_FIGHTFALL
        } else if self.vel_x < 0 {
            SEQ_EFIGHTFALL
        } else {
            kid.dropped_out = false;
            SEQ_EFIGHTFALLFWD
        };
        self.jump_seq(seq);
        self.anim_char(audio);
        self.reread_blocks();
    }

    /// AUTO.S:638–687 checks the landing and Kid's row only at the edge.
    fn follow_kid(&self, bp: &Blueprint, kid: &mut KidState) -> Option<u8> {
        if matches!(kid.action, 2 | 6) {
            return None;
        }
        let front = rdblock(
            bp,
            self.room,
            self.block_x + dir_step(self.face),
            self.block_y,
        );
        if barrier_code(front.obj_id) == 0 {
            if !is_space(front.obj_id) {
                return Some(SEQ_ADVANCE);
            }
            let below = rdblock(bp, front.room, front.bx, front.by + 1).obj_id;
            if !matches!(below, SPIKES | LOOSE)
                && barrier_code(below) == 0
                && !is_space(below)
                && kid.block_y == self.block_y + 1
            {
                return Some(SEQ_ADVANCE);
            }
        }
        kid.dropped_out = false;
        Some(SEQ_RETREAT)
    }

    fn run_ai(
        &mut self,
        bp: &Blueprint,
        kid: &mut KidState,
        enemy_alert: u8,
        rng: &mut Rng,
        wait_for_song: bool,
    ) {
        let dist = self.dist_to_kid(kid);
        let p = usize::from(self.prog.min(11));

        // 1. Not yet en garde -> Alert state (`AUTO.S:467-512`)
        if self.sword < 2 {
            if !kid.alive {
                return;
            }
            // AUTO.S:473–497 goes straight to the visibility check for a
            // same-row overlap. Otherwise Alert consumes the sound once,
            // even if GuardCtrl cannot act on this frame (CTRL.S:736–754).
            let close = kid.block_y == self.block_y && (-8..0).contains(&dist);
            let heard = !close && core::mem::take(&mut self.alert_heard);
            if self.posn != 166 || matches!(self.action, 4 | 5) {
                return;
            }
            if dist < 0 && !close {
                if heard && dist < -4 {
                    self.jump_seq(SEQ_ALERTTURN);
                }
            } else if enemy_alert >= 1 && !wait_for_song {
                // AUTO.S:496–505 gates only DoEngarde. A turn is still possible.
                self.sword = 2;
                self.jump_seq(SEQ_GUARDENGARDE);
            }
            return;
        }

        // 2. En garde fighting state (`AUTO.S:520-850` `EnGarde` + `GenFight`)
        if self.posn == 166 || self.posn < 150 {
            return;
        }

        let is_ready = matches!(self.posn, 158 | 170 | 171);
        if enemy_alert < 2 {
            // AUTO.S:520–538 decides before FightCtrl checks the current pose.
            // A visible Kid separated by a gap or barrier keeps the guard waiting.
            let command = if enemy_alert == 1 {
                None
            } else if kid.dropped_out {
                self.follow_kid(bp, kid)
            } else if self.char_id != 4 && self.char_id != 1 {
                Some(SEQ_GOALERTSTAND)
            } else {
                None
            };
            if !is_ready || self.action >= 2 {
                return;
            }
            // CTRL.S:766–794 bypasses the low-alert branch on loose floor.
            if dist < -4 && rdblock(bp, self.room, self.block_x, self.block_y).obj_id == LOOSE {
                self.jump_seq(SEQ_TURNENGARDE);
            } else if let Some(seq) = command {
                if seq == SEQ_GOALERTSTAND {
                    self.sword = 0;
                }
                self.jump_seq(seq);
            }
            return;
        }

        if mercy_pause(dist, kid.posn, kid.action) {
            return;
        }

        // SHADCTRL runs AutoCtrl before FightCtrl (CTRL.S:509–534,759–762).
        // The rolls count even when this frame cannot accept a command.
        let duel = (kid.sword_drawn == 2 && (TOO_CLOSE..STRIKE_RANGE2).contains(&dist))
            .then(|| self.duel_input(p, self.posn, kid.posn, rng));
        let advance = kid.sword_drawn == 2
            && (STRIKE_RANGE2..TOO_FAR).contains(&dist)
            && self.maybe_advance(p, rng);
        if self.action >= 2 {
            return;
        }
        if dist < -4 && is_ready {
            self.jump_seq(SEQ_TURNENGARDE);
            return;
        }
        if let Some(input) = duel {
            if input.action() && matches!(self.posn, 150 | 161) {
                self.jump_seq(SEQ_BLOCKTOSTRIKE);
            } else if input.action() && (is_ready || matches!(self.posn, 157 | 165)) {
                self.jump_seq(SEQ_STRIKE);
            } else if self.posn == 161 {
                self.jump_seq(SEQ_RETREAT);
            } else if input.up() && self.posn == 167 {
                self.jump_seq(SEQ_STRIKEBLOCK);
            } else if input.up() && kid.posn == 152 && (is_ready || matches!(self.posn, 168 | 165))
            {
                self.jump_seq(SEQ_READYBLOCK);
            }
            return;
        }
        if self.posn == 161 {
            self.jump_seq(SEQ_RETREAT);
            return;
        }
        if !is_ready || (self.refract > 0 && !advance) {
            return;
        }

        // AUTO.S outofrange waits for a runner or jumper coming toward the guard.
        // When both face the same way, pursue across solid ground.
        if dist >= TOO_FAR {
            if self.face != kid.face && (7..=14).contains(&kid.posn) {
                if dist < RUN_THRES {
                    self.jump_seq(SEQ_STRIKE);
                }
                return;
            }
            if self.face != kid.face && (34..=43).contains(&kid.posn) {
                if dist < JUMP_THRES {
                    self.jump_seq(SEQ_STRIKE);
                }
                return;
            }
            let inf = rdblock(
                bp,
                self.room,
                self.block_x + dir_step(self.face),
                self.block_y,
            );
            let inf2 = rdblock(
                bp,
                self.room,
                self.block_x + dir_step(self.face) * 2,
                self.block_y,
            );
            if is_space(inf.obj_id) || is_space(inf2.obj_id) {
                self.jump_seq(SEQ_RETREAT);
                return;
            }
            if barrier_code(inf.obj_id) == 0 {
                self.jump_seq(SEQ_ADVANCE);
            }
            return;
        }

        // `:tooclose` (`AUTO.S:624-629`): retreat if chasing same direction, else advance/strike
        if dist < TOO_CLOSE {
            if self.face == kid.face {
                self.jump_seq(SEQ_RETREAT);
            } else {
                self.jump_seq(SEQ_ADVANCE);
            }
            return;
        }

        // Unarmed or off-guard Kid -> advance & strike!
        if kid.sword_drawn < 2 {
            if dist >= STRIKE_RANGE2 {
                self.jump_seq(SEQ_ADVANCE);
            } else if dist >= OFFGUARD_THRES {
                self.jump_seq(SEQ_STRIKE);
            }
            return;
        }

        // Between `STRIKE_RANGE2` (29) and `TOO_FAR` (35): MaybeAdvance
        if advance {
            let inf = rdblock(
                bp,
                self.room,
                self.block_x + dir_step(self.face),
                self.block_y,
            );
            if !is_space(inf.obj_id) && barrier_code(inf.obj_id) == 0 {
                self.jump_seq(SEQ_ADVANCE);
            }
        }
    }

    pub fn push_to_draw_lists(&self, bp: &Blueprint, level_num: u8, lists: &mut DrawLists) {
        self.push_to_draw_lists_with_tables(bp, level_num, &[], lists);
    }

    /// Supply the same image tables used for drawing so GETEDGES can measure the current frame.
    pub fn push_to_draw_lists_with_tables(
        &self,
        bp: &Blueprint,
        level_num: u8,
        ch_tables: &[Option<&ImageTable>],
        lists: &mut DrawLists,
    ) {
        if !self.active {
            return;
        }
        let (tab_idx, img_id) = self.frame.decode_image();
        if img_id == 0 {
            return;
        }
        // `DRAWGUARD` / `DrawShifted` (`GAMEBG.S:420-472`): +1px shift flips Apple II NTSC red/blue uniform!
        let shifted_x = if self.char_id == 2 && self.guard_color {
            self.fchar_x + 1
        } else {
            self.fchar_x
        };
        let xco = shifted_x.div_euclid(7);
        let offset = shifted_x.rem_euclid(7) as u8;
        let mirror = matches!(self.face, Direction::Right);
        let op = if self.char_id == 1 && tab_idx != 3 {
            HiresOp::Eor
        } else {
            HiresOp::Mask
        };

        let clip = self.compute_crop_rect(bp, level_num, ch_tables);

        lists.mid.push(MidCmd {
            xco,
            offset,
            yco: self.fchar_y,
            image: img_id,
            table: MidTable::Char(tab_idx),
            op,
            mirror,
            kind: MidDrawKind::LayWithSave,
            clip,
        });

        if self.alive {
            push_sword_overlay(self.frame, shifted_x, self.fchar_y, self.face, clip, lists);
        }

        // `SETUPCOMIX` (`GAMEBG.S:965-1038`): blue impact star (`odd x`) when opponent takes damage
        if self.hit_star_ticks > 0 {
            let sx = (shifted_x | 1).max(1);
            lists.mid.push(MidCmd {
                xco: sx.div_euclid(7),
                offset: sx.rem_euclid(7) as u8,
                yco: (self.fchar_y - 18).max(20),
                image: 0x41,
                table: MidTable::Char(0),
                op: HiresOp::Mask,
                mirror: false,
                kind: MidDrawKind::LayWithSave,
                clip: ClipRect::FULL_SCREEN,
            });
        }
    }
}

// EnGarde waits for a stunned opponent to recover (AUTO.S:544–556).
fn mercy_pause(distance: i16, pose: u8, action: u8) -> bool {
    distance >= TOO_CLOSE && (102..=117).contains(&pose) && action == 5
}

/// Automated `KidProg` combat controller (`AUTO.S:449`, `guardprog = 10`) for `LEVEL0` Demo!
pub fn demo_kid_fight_input(
    kid: &KidState,
    guard: &GuardState,
    enemy_alert: u8,
    rng: &mut Rng,
) -> InputState {
    if !guard.active || !guard.alive || enemy_alert < 2 || kid.posn < 150 || kid.posn == 166 {
        return InputState::default();
    }
    let dist = kid.dist_to_guard(guard);
    if mercy_pause(dist, guard.posn, guard.action) {
        return InputState::default();
    }
    let fwd = match kid.face {
        Direction::Right => InputState::RIGHT,
        Direction::Left => InputState::LEFT,
    };
    let back = match kid.face {
        Direction::Right => InputState::LEFT,
        Direction::Left => InputState::RIGHT,
    };

    // KidProg uses the same decisions as GuardProg (AUTO.S EnGarde and GenFight).
    if dist >= TOO_FAR {
        return InputState::from_bits(fwd);
    }
    if dist < TOO_CLOSE {
        return InputState::from_bits(if kid.face == guard.face { back } else { fwd });
    }
    // InRange bypasses GenFight altogether against an unarmed opponent.
    if guard.sword != 2 {
        if guard.refract > 0 {
            return InputState::default();
        }
        return InputState::from_bits(if dist >= STRIKE_RANGE2 {
            fwd
        } else {
            InputState::ACTION
        });
    }
    if dist >= STRIKE_RANGE2 {
        return if guard.maybe_advance(10, rng) {
            InputState::from_bits(fwd)
        } else {
            InputState::default()
        };
    }

    guard.duel_input(10, kid.posn, guard.posn, rng)
}

/// Renders a character's sword sprite from `SWORD_TAB` (`IMG.CHTAB3`, table index 2)
/// matching `CTRLSUBS.S` `SETUPSWORD` with inherited character `ClipRect`.
pub fn push_sword_overlay(
    frame: FrameDef,
    fchar_x: i16,
    fchar_y: i16,
    face: Direction,
    clip: ClipRect,
    lists: &mut DrawLists,
) {
    let sw_id = frame.sword_frame();
    if sw_id == 0 {
        return;
    }
    let Some(sw) = SWORD_TAB.get(usize::from(sw_id - 1)) else {
        return;
    };
    if sw.image == 0 {
        return;
    }
    let sx = add_dir_x(fchar_x, face, i16::from(sw.dx));
    let sy = fchar_y + i16::from(sw.dy);
    let xco = sx.div_euclid(7);
    let offset = sx.rem_euclid(7) as u8;
    let mirror = matches!(face, Direction::Right);

    lists.mid.push(MidCmd {
        xco,
        offset,
        yco: sy,
        image: sw.image,
        table: MidTable::Char(2), // IMG.CHTAB3
        op: HiresOp::Mask,
        mirror,
        kind: MidDrawKind::LayWithSave,
        clip,
    });
}

/// `CHECKALERT` (`MISC.S` lines 827-968):
/// - `0`: different room/row, wall (`BLOCK`/`PANELWIF`/`PANELWOF`) blocking vision, stairs, or Mouse/non-Lv12 Shadow
/// - `1`: gap, `LOOSE` floor, closed `GATE` (`<28`), or non-leftmost `SLICER` between them
/// - `2`: clear stretch of floor between Kid and Guard!
pub fn compute_enemy_alert(
    bp: &Blueprint,
    level_num: u8,
    kid: &KidState,
    guard: &GuardState,
) -> u8 {
    if !guard.active || !guard.alive || !kid.alive {
        return 0;
    }
    if guard.char_id == 24 || (guard.char_id == 1 && level_num != 12) {
        return 0;
    }
    if kid.posn == 0 || (219..229).contains(&kid.posn) {
        return 0;
    }
    if guard.room != kid.room || guard.block_y != kid.block_y {
        return 0;
    }

    let lo = kid.block_x.min(guard.block_x);
    let hi = kid.block_x.max(guard.block_x);
    let mut alert = 2u8;
    for bx in lo..=hi {
        let hit = rdblock(bp, kid.room, bx, kid.block_y);
        if matches!(hit.obj_id, BLOCK | PANELWIF | PANELWOF) {
            return 0;
        }
        if is_space(hit.obj_id) || hit.obj_id == LOOSE {
            alert = 1;
        }
        if hit.obj_id == SLICER && bx != lo {
            alert = 1;
        }
        if hit.obj_id == GATE && (hit.spec >> 2) < 28 && bx != hi {
            alert = 1;
        }
    }
    alert
}

/// STABCHAR (MISC.S:404-418) checks for exactly SPACE behind the victim.
/// GETBEHIND uses the victim's stored column. GETDIST uses the frame left by DoShad.
fn stab_fall_offset(
    bp: &Blueprint,
    room: u8,
    block_x: i16,
    block_y: i16,
    face: Direction,
    base_x: i16,
    hp: u8,
) -> Option<i16> {
    if hp != 0 || rdblock(bp, room, block_x - dir_step(face), block_y).obj_id != SPACE {
        return None;
    }
    let distance = dist_to_eob_from(base_x, face);
    (distance >= 4).then_some(distance - 14)
}

/// `CHECKSTRIKE` + `CHECKSTAB` + `STABCHAR` (`AUTO.S:914-1040`, `MISC.S:380-444`):
/// resolves sword clashes, blocks, defenseless instant kills, knock-off-ledge kills,
/// and Level 12 2-way `unholy` damage sharing!
pub fn resolve_sword_combat(
    bp: &Blueprint,
    level_num: u8,
    kid: &mut KidState,
    guard: &mut GuardState,
    ch_tables: &[Option<&ImageTable>],
    audio: &mut AudioQueue,
) {
    let frame = get_frame_def(guard.char_id, guard.posn);
    // Standalone callers have no game-wide random stream to advance.
    resolve_sword_combat_with_frame(
        bp,
        level_num,
        kid,
        guard,
        frame,
        &mut Rng::default(),
        ch_tables,
        audio,
    );
}

/// LOADKID and LOADSHAD copy 16 bytes. Fdx and Fcheck remain outside that
/// range even when Kid is the victim (GAMEEQ.S:391–403, CTRLSUBS.S:1916–1946).
#[allow(clippy::too_many_arguments)]
pub(crate) fn resolve_sword_combat_with_frame(
    bp: &Blueprint,
    level_num: u8,
    kid: &mut KidState,
    guard: &mut GuardState,
    loaded_frame: FrameDef,
    rng: &mut Rng,
    ch_tables: &[Option<&ImageTable>],
    audio: &mut AudioQueue,
) {
    if !guard.active || !guard.alive || !kid.alive || kid.room != guard.room {
        return;
    }
    if kid.block_y != guard.block_y || (219..229).contains(&kid.posn) {
        return;
    }

    let mut kid_stabbed = false;
    let mut guard_stabbed = false;

    // 1. Test Guard striking Kid
    if guard.sword == 2 && matches!(guard.posn, 153 | 154) {
        let dist = guard.dist_to_kid(kid);
        if (BLOCK_RANGE1..BLOCK_RANGE2).contains(&dist) && matches!(kid.posn, 150 | 161) {
            kid.posn = 161;
            kid.frame = get_frame_def(0, 161);
            guard.just_blocked = BLOCK_TIME;
            guard.jump_seq(SEQ_BLOCKEDSTRIKE);
            guard.anim_char(audio);
            audio.push(SoundId::SwordClash);
        } else if guard.posn == 154 {
            let min_r = if kid.sword_drawn == 2 {
                STRIKE_RANGE1
            } else {
                OFFGUARD_THRES
            };
            if (min_r..STRIKE_RANGE2).contains(&dist) {
                kid_stabbed = true;
            }
        }
    }

    // 2. Test Kid striking Guard
    if kid.sword_drawn == 2 && matches!(kid.posn, 153 | 154) {
        let dist = kid.dist_to_guard(guard);
        if (BLOCK_RANGE1..BLOCK_RANGE2).contains(&dist) && matches!(guard.posn, 150 | 161) {
            guard.posn = 161;
            guard.frame = get_frame_def(guard.char_id, 161);
            kid.jump_seq(SEQ_BLOCKEDSTRIKE);
            kid.anim_char(audio);
            audio.push(SoundId::SwordClash);
        } else if kid.posn == 154 {
            let min_r = if guard.sword == 2 {
                STRIKE_RANGE1
            } else {
                OFFGUARD_THRES
            };
            if (min_r..STRIKE_RANGE2).contains(&dist) {
                guard_stabbed = true;
            }
        }
    }

    // Player wins simultaneous tie (`:doublestab` in `AUTO.S:1036`)
    if guard_stabbed {
        kid_stabbed = false;
        guard.hit_star_ticks = 3;
        audio.push(SoundId::GuardHurt);

        if guard.char_id != 4 {
            let dmg = if guard.sword != 2 { 100 } else { 1 };
            guard.hp = guard.hp.saturating_sub(dmg);
        }
        // `chgmeters` 2-way `unholy` damage sharing on Level 12 (`TOPCTRL.S:1313-1330`)
        if guard.char_id == 1 {
            kid.hp = kid.hp.saturating_sub(1);
            kid.flash_rgb = Some([210, 20, 20]);
            kid.flash_ticks = 2;
            kid.hit_star_ticks = 3;
            if kid.hp == 0 {
                kid.alive = false;
                kid.inverted = false;
                kid.sword_drawn = 0;
                kid.jump_seq(SEQ_STABKILL);
            }
        }

        if guard.hp == 0 {
            guard.kill(level_num, audio);
        }
        if let Some(dx) = stab_fall_offset(
            bp,
            guard.room,
            guard.block_x,
            guard.block_y,
            guard.face,
            frame_base_x(guard.x, guard.face, loaded_frame),
            guard.hp,
        ) {
            guard.x = add_dir_x(guard.x, guard.face, dx);
            guard.block_y += 1;
            guard.jump_seq(SEQ_FIGHTFALL);
        } else {
            guard.y = floor_y_for(guard.block_y);
            guard.vel_y = 0;
            guard.jump_seq(if guard.alive {
                SEQ_STABBED
            } else {
                SEQ_STABKILL
            });
        }
        guard.anim_char(audio);
        guard.setup_char();
        // AUTO.S:1018–1024 calls RndP for its program index after StabChar.
        // The byte is discarded even for a lethal hit or a skeleton.
        rng.next_u8();
        guard.refract = REFRAC_TIMER[usize::from(guard.prog.min(11))];
    }

    if kid_stabbed {
        let dmg = if kid.sword_drawn != 2 { 100 } else { 1 };
        kid.hp = kid.hp.saturating_sub(dmg);
        kid.flash_rgb = Some([210, 20, 20]);
        kid.flash_ticks = 2;
        kid.hit_star_ticks = 3;
        audio.push(SoundId::KidHurt);

        // 2-way `unholy` damage: Shadow hurting Kid also hurts Shadow (`TOPCTRL.S:1313-1330`)
        if guard.char_id == 1 {
            guard.hp = guard.hp.saturating_sub(1);
            guard.hit_star_ticks = 3;
            if guard.hp == 0 {
                guard.kill(level_num, audio);
                guard.jump_seq(SEQ_STABKILL);
                guard.anim_char(audio);
            }
        }

        if kid.hp == 0 {
            kid.alive = false;
            kid.inverted = false;
            kid.sword_drawn = 0;
        }
        if let Some(dx) = stab_fall_offset(
            bp,
            kid.room,
            kid.block_x,
            kid.block_y,
            kid.face,
            frame_base_x(kid.x, kid.face, loaded_frame),
            kid.hp,
        ) {
            kid.x = add_dir_x(kid.x, kid.face, dx);
            kid.block_y += 1;
            kid.jump_seq(SEQ_FIGHTFALL);
        } else {
            kid.y = floor_y_for(kid.block_y);
            kid.vel_y = 0;
            kid.jump_seq(if kid.alive { SEQ_STABBED } else { SEQ_STABKILL });
        }
        kid.anim_char(audio);
        kid.setup_char();
        kid.get_edges(ch_tables);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::level::BLUEPRINT_SIZE;

    #[test]
    fn guard_pursues_a_fleeing_runner_but_waits_for_an_incoming_one() {
        let mut bp = Blueprint::from_bytes(&[0; BLUEPRINT_SIZE]).unwrap();
        bp.blue_type.fill(FLOOR);
        let mut guard = GuardState::default();
        guard.spawn_for_room(&bp, 2, 1);
        guard.sword = 2;
        guard.prog = 7; // no random advances
        guard.gd_timer = 5;
        guard.posn = 171;
        let mut kid = KidState::default();
        kid.room = guard.room;
        kid.x = guard.x + 50;
        kid.posn = 10;
        kid.face = Direction::Left;
        let mut rng = Rng::default();
        let idle = guard.seq_ptr;
        guard.run_ai(&bp, &mut kid, 2, &mut rng, false);
        assert_eq!(guard.seq_ptr, idle);
        kid.face = Direction::Right;
        guard.run_ai(&bp, &mut kid, 2, &mut rng, false);
        assert_eq!(guard.seq_ptr, seq_entrypoint(SEQ_ADVANCE).unwrap());
        bp.set_tile(1, (guard.block_x + 2) as usize, SPACE, 0);
        guard.run_ai(&bp, &mut kid, 2, &mut rng, false);
        assert_eq!(guard.seq_ptr, seq_entrypoint(SEQ_RETREAT).unwrap());
    }

    #[test]
    fn vizier_defeat_survives_a_room_cut_but_not_a_level_reset() {
        let mut bp = Blueprint::from_bytes(&[0; BLUEPRINT_SIZE]).unwrap();
        bp.gd_start_block[1] = 30;
        let mut guard = GuardState::default();
        let mut audio = AudioQueue::new();
        let mut mover = MoverState::new();

        guard.spawn_for_room(&bp, 13, 1);
        guard.on_room_cut(&bp, 13, 1, 2, Some(1));
        assert!(!guard.finish_vizier_defeat(&mut bp, &mut mover, &mut audio));
        assert!(!guard.vizier_killed && !mover.exit_open);

        guard.spawn_for_room(&bp, 13, 1);
        guard.kill(13, &mut audio);
        guard.reset_level();
        assert!(!guard.finish_vizier_defeat(&mut bp, &mut mover, &mut audio));
        assert!(!guard.vizier_killed && !mover.exit_open);

        guard.spawn_for_room(&bp, 13, 1);
        guard.kill(13, &mut audio);
        guard.on_room_cut(&bp, 13, 1, 2, Some(1));
        assert!(guard.finish_vizier_defeat(&mut bp, &mut mover, &mut audio));
        assert!(guard.vizier_killed && mover.exit_open);
        assert!(!audio.drain_bytes().into_iter().any(SoundId::is_music));
        assert_eq!(audio.poll_song(true), Some(SoundId::UpstairsMusic));
        assert_eq!(audio.drain_bytes(), [SoundId::UpstairsMusic as u8]);
        assert!(!guard.finish_vizier_defeat(&mut bp, &mut mover, &mut audio));
        assert!(!audio.song_pending());
        assert!(audio.drain_bytes().is_empty());
    }

    #[test]
    fn peaceful_shadow_merge_requires_crossing_and_keeps_shadow_motion() {
        let mut bp = Blueprint::from_bytes(&[0; BLUEPRINT_SIZE]).unwrap();
        let mut guard = GuardState::default();
        let mut kid = KidState::default();
        let mut mover = MoverState::new();
        let mut rng = Rng::default();
        let mut audio = AudioQueue::new();
        guard.spawn_special(
            1,
            15,
            100,
            floor_y_for(0),
            0,
            Direction::Right,
            SEQ_STAND,
            4,
            3,
        );
        kid.room = 15;
        kid.face = Direction::Left;
        kid.offguard = true;
        kid.x = guard.x;
        assert!(!guard.run_shadow_ai(
            &mut bp,
            12,
            &mut kid,
            2,
            &mut mover,
            &mut rng,
            &[],
            &mut audio
        ));
        assert!(guard.active && !guard.merged);

        guard.jump_seq(SEQ_STEPFWD1);
        guard.anim_char(&mut audio);
        kid.x = guard.x - 1;
        guard.vel_x = 2;
        assert!(guard.run_shadow_ai(
            &mut bp,
            12,
            &mut kid,
            2,
            &mut mover,
            &mut rng,
            &[],
            &mut audio
        ));
        assert!(guard.merged && !guard.active);
        assert_eq!(guard.merge_timer, 42);
        for _ in 0..84 {
            assert_eq!(audio.poll_song(false), None);
        }
        assert_eq!(audio.poll_song(true), Some(SoundId::RejoinMusic));
        assert_eq!((kid.x, kid.y, kid.face), (guard.x, guard.y, guard.face));
        assert_eq!(
            (kid.action, kid.posn, kid.seq_ptr),
            (guard.action, guard.posn, guard.seq_ptr)
        );
        assert_eq!((kid.vel_x, kid.vel_y), (guard.vel_x, guard.vel_y));
        assert_eq!((kid.hp, kid.max_hp), (4, 4));
    }
}
