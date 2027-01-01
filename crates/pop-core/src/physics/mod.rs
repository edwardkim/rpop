//! Kid physics, animation bytecode interpreter, input controller, barrier collision,
//! floor/ledge checks, dungeon hazard/pickup interactions, sword fighting (`FightCtrl`),
//! and room transitions ported from `CTRL.S`, `CTRLSUBS.S`, `COLL.S`, `SUBS.S`,
//! `TABLES.S`, and `AUTO.S`.

use crate::anim::framedef::{F_ODD_X, FrameDef, get_frame_def};
use crate::anim::seqtable::*;
use crate::audio::{AudioQueue, SoundId};
use crate::combat::{BLOCK_THRES, GuardState, SWORD_THRES, push_sword_overlay};
use crate::game::character::Direction;
use crate::game::level::{Blueprint, NUM_ROOMS, ROOM_COLS, ROOM_ROWS};
use crate::input::InputState;
use crate::objects::MoverState;
use crate::render::bgdata::*;
use crate::render::lists::{DrawLists, MidCmd, MidDrawKind, MidTable};
use crate::video::{ClipRect, HiresOp, ImageTable};

mod crop;

// Coordinate constants from `TABLES.S`, `EQ.S`, `GAMEEQ.S`, `CTRL.S`, `AUTO.S`
pub const SCRN_LEFT: i16 = 58;
pub const SCRN_WIDTH: i16 = 140;
pub const SCRN_RIGHT: i16 = SCRN_LEFT + SCRN_WIDTH - 1; // 197
pub const SCRN_TOP: i16 = 0;
pub const SCRN_BOTTOM: i16 = 191;

pub const ANGLE: i16 = 7;
pub const BLOCK_HEIGHT: i16 = 63;
pub const VERT_DIST: i16 = 10;

/// Floor Y coordinates indexed by `block_y + 1` (`block_y` in `-1..=3`), from `TABLES.S`.
pub const FLOOR_Y: [i16; 5] = [
    SCRN_BOTTOM - 3 * BLOCK_HEIGHT - VERT_DIST, // -8  (row -1)
    SCRN_BOTTOM - 2 * BLOCK_HEIGHT - VERT_DIST, // 55  (row 0)
    SCRN_BOTTOM - BLOCK_HEIGHT - VERT_DIST,     // 118 (row 1)
    SCRN_BOTTOM - VERT_DIST,                    // 181 (row 2)
    SCRN_BOTTOM + BLOCK_HEIGHT - VERT_DIST,     // 244 (row 3)
];

/// Block top Y coordinates indexed by `block_y + 1` (`block_y` in `-1..=3`), from `TABLES.S`.
pub const BLOCK_TOP: [i16; 5] = [
    SCRN_BOTTOM + 1 - 4 * BLOCK_HEIGHT, // -60
    SCRN_BOTTOM + 1 - 3 * BLOCK_HEIGHT, // 3
    SCRN_BOTTOM + 1 - 2 * BLOCK_HEIGHT, // 66
    SCRN_BOTTOM + 1 - BLOCK_HEIGHT,     // 129
    SCRN_BOTTOM + 1,                    // 192
];

// Gravity & fall constants (`SUBS.S`, `CTRL.S`)
const ACCEL_GRAVITY: i16 = 3;
const TERM_VELOCITY: i16 = 33;
const OOF_VELOCITY: i16 = 22;
const DEATH_VELOCITY: i16 = 33;
const GRAB_SPEED: i16 = 32;
const GRAB_LEAD: i16 = 25;
const GRAB_REACH: i16 = -8;
const STUN_TIME: u8 = 12;
const STEP_OFF_FWD: i16 = 3;
const STEP_OFF_BACK: i16 = 8;
const JUMP_BACK_THRES: i16 = 6;
const JUMPUP_ANGLE: i16 = -6;
const GCLIMB_THRES: u8 = 6;
const GATE_MARGIN: u8 = 6;
const STAIR_THRES: u8 = 30;
const GD_PATIENCE: u8 = 15;
const MAX_MAX_HP: u8 = 10;

// Run-jump calibration (`CTRL.S` lines 1746-1750)
const RJ_CHANGE: i16 = 4;
const RJ_LOOKAHEAD: i16 = 1;
const RJ_LEAD_DIST: i16 = 14;
const RJ_MAX_FUJ_BAK: i16 = 8;
const RJ_MAX_FUJ_FWD: i16 = 2;

// Barrier distances (`COLL.S` lines 55-56): 0=clear, 1=panel/gate, 2=flask, 3=mirror/slicer, 4=block
const BAR_L: [i16; 5] = [0, 12, 2, 0, 0];
const BAR_R: [i16; 5] = [0, 0, 9, 11, 0];

// Screen cut thresholds (`AUTO.S` lines 49-54)
const TOP_CUT_EDGE_PL: i16 = SCRN_TOP + 10;
const BOT_CUT_EDGE: i16 = SCRN_BOTTOM + 24;
const LEFT_CUT_EDGE: i16 = SCRN_LEFT - 4;
const RIGHT_CUT_EDGE: i16 = SCRN_RIGHT + 4;

/// Result of `RDBLOCK` (`CTRLSUBS.S` lines 149-174).
#[derive(Debug, Clone, Copy)]
pub struct BlockHit {
    pub obj_id: u8,
    pub spec: u8,
    pub room: u8,
    pub bx: i16,
    pub by: i16,
}

/// CTRLSUBS.S GETEDGES uses each character's current image dimensions.
pub(crate) struct CharacterEdges {
    pub(crate) left: i16,
    right: i16,
    pub(crate) cd_left: i16,
    pub(crate) cd_right: i16,
    pub(crate) height: u8,
}

impl CharacterEdges {
    pub(crate) fn new(
        frame: FrameDef,
        fchar_x: i16,
        face: Direction,
        ch_tables: &[Option<&ImageTable>],
    ) -> Self {
        let (table, image) = frame.decode_image();
        let (bytes, height) = ch_tables
            .get(usize::from(table))
            .and_then(|opt| *opt)
            .and_then(|tbl| tbl.get(image))
            .map_or((2, 36), |sprite| (sprite.width, sprite.height));
        let width = (i16::from(bytes) * 7 + 1) / 2;
        let edge = fchar_x.div_euclid(2) + SCRN_LEFT;
        let left = if face == Direction::Left {
            edge
        } else {
            edge - width
        };
        let right = left + width;
        let thin = if frame.is_thin() { 3 } else { 0 };
        Self {
            left,
            right,
            cd_left: left + thin,
            cd_right: right - thin,
            height,
        }
    }

    /// GETEDGES maps an offscreen top edge to scanline zero (CTRLSUBS.S:1105–1123).
    fn top(&self, fchar_y: i16) -> i16 {
        let y = fchar_y - i16::from(self.height) + 1;
        if (SCRN_TOP..=SCRN_BOTTOM).contains(&y) {
            y
        } else {
            0
        }
    }
}

pub(crate) fn gate_is_open(spec: u8, height: u8) -> bool {
    (spec >> 2) + GATE_MARGIN >= height
}

/// COLL.S getleftbar/getrightbar. The caller supplies the column in the
/// coordinate system of the collision check.
pub(crate) fn barrier_edges(obj: u8, bx: i16) -> Option<(i16, i16)> {
    let code = usize::from(barrier_code(obj));
    let edge = block_edge(bx) + ANGLE;
    (code != 0).then_some((edge + BAR_L[code], edge + 13 - BAR_R[code]))
}

/// Edge-triggered joystick/keyboard state mirroring `clrF/B/U/D/btn` in `CTRL.S`.
#[derive(Debug, Clone, Copy, Default)]
pub struct ControlFlags {
    pub raw_x: i8,
    pub raw_y: i8,
    pub btn: bool,

    pub clr_left: bool,
    pub clr_right: bool,
    pub clr_up: bool,
    pub clr_down: bool,
    pub clr_btn: bool,

    // CLRJSTK (SPECIALK.S): clr_* means unused (-1), a bit here means
    // consumed (+1), and neither means ready (0). Store physical directions
    // so turning around does not change which key has been consumed.
    used: u16,
}

impl ControlFlags {
    pub fn update_from_input(&mut self, input: InputState) {
        self.raw_x = i8::from(input.right()) - i8::from(input.left());
        self.raw_y = i8::from(input.down()) - i8::from(input.up());
        self.btn = input.action();

        // Opposing keys center the corresponding joystick axis. Releasing a
        // consumed key rearms it, but an unused press survives a release.
        let mut held = input.bits();
        if self.raw_x == 0 {
            held &= !(InputState::LEFT | InputState::RIGHT);
        }
        if self.raw_y == 0 {
            held &= !(InputState::UP | InputState::DOWN);
        }
        self.used &= held;
        let fresh = InputState::from_bits(held & !self.used);
        self.clr_left |= fresh.left();
        self.clr_right |= fresh.right();
        self.clr_up |= fresh.up();
        self.clr_down |= fresh.down();
        self.clr_btn |= fresh.action();
    }

    fn consume(&mut self, buttons: u16) {
        self.used |= buttons;
        let buttons = InputState::from_bits(buttons);
        self.clr_left &= !buttons.left();
        self.clr_right &= !buttons.right();
        self.clr_up &= !buttons.up();
        self.clr_down &= !buttons.down();
        self.clr_btn &= !buttons.action();
    }

    /// CTRL.S clrall resets the directions to 0 and leaves the button alone.
    pub fn clear_all_dirs(&mut self) {
        self.clr_left = false;
        self.clr_right = false;
        self.clr_up = false;
        self.clr_down = false;
        self.used &= InputState::ACTION;
    }

    fn oriented_x(&self, face: Direction) -> (i8, bool, bool) {
        match face {
            Direction::Left => (self.raw_x, self.clr_left, self.clr_right),
            Direction::Right => (-self.raw_x, self.clr_right, self.clr_left),
        }
    }

    fn consume_fwd(&mut self, face: Direction) {
        self.consume(match face {
            Direction::Left => InputState::LEFT,
            Direction::Right => InputState::RIGHT,
        });
    }

    fn consume_back(&mut self, face: Direction) {
        self.consume(match face {
            Direction::Left => InputState::RIGHT,
            Direction::Right => InputState::LEFT,
        });
    }
}

/// Playable Prince (Kid) runtime state mirroring `Char*` and `Kid*` zero-page variables.
#[derive(Debug, Clone)]
pub struct KidState {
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
    pub alive: bool,
    pub hp: u8,
    pub max_hp: u8,
    pub has_sword: bool,
    /// `0` = sheathed, `2` = en garde (`CharSword`).
    pub sword_drawn: u8,
    pub offguard: bool,
    pub repeat: u8,
    pub stunned: u8,
    pub weightless: u8,
    pub rjump_flag: u8,
    pub cut_timer: u8,
    pub jar_dir: i8, // +1 above, -1 below
    pub pending_potion: Option<u8>,
    pub went_upstairs: bool,
    /// `INVERTY` upside-down screen state (Level 9 potion #4).
    pub inverted: bool,
    /// Set for 1 tick when Kid running-jumps through the Level 4 Mirror (`SMASHMIRROR`).
    pub smashed_mirror: bool,
    /// A combat fall requests pursuit until the guard follows or refuses the drop.
    pub dropped_out: bool,
    /// True while Kid has fought a guard (selects `s_Heroic` vs `s_Accid` death music).
    pub heroic: bool,
    /// Brief red impact star counter (`SETUPCOMIX` in `GAMEBG.S`).
    pub hit_star_ticks: u8,
    /// Pending colored screen flash (`Some(([r,g,b], ticks))`).
    pub flash_rgb: Option<[u8; 3]>,
    pub flash_ticks: u8,
    /// Kid's contribution to `alertguard` this tick, including silent taps.
    pub alert_guard_sound: bool,
    /// Direction of most recent room cut (`0`=L, `1`=R, `2`=U, `3`=D) for `transferguard`/`updateguard`.
    pub last_cut_dir: Option<u8>,
    /// Set on Level 3 when cutting left out of Room 7 (`milestone3`).
    pub level3_milestone_hit: bool,
    /// Set on Level 12 when cutting right out of Room 18 (`stealsword`).
    pub level12_steal_sword_hit: bool,
    row_changed: bool,

    // Cached frame & bounding edges (`FChar*`, `GETEDGES`)
    pub frame: FrameDef,
    pub im_height: u8,
    pub fchar_x: i16,
    pub fchar_y: i16,
    pub left_ej: i16,
    pub right_ej: i16,
    pub top_ej: i16,
    pub cd_left_ej: i16,
    pub cd_right_ej: i16,
    pub left_block: i16,
    pub right_block: i16,
    pub top_block: i16,
    pub bottom_block: i16,

    // Collision history buffers (`COLL.S`: `CD*` / `SN*`)
    block_y_last: i16,
    cd_last: [u8; 10],
    sn_last: [u8; 10],
    cd_this: [u8; 10],
    sn_this: [u8; 10],
    // Keep the column in the player's coordinate system, including diagonal neighbors.
    cd_columns: [i16; ROOM_COLS],
    cd_above: [u8; 10],
    sn_above: [u8; 10],
    cd_below: [u8; 10],
    sn_below: [u8; 10],

    pub ctrl: ControlFlags,
}

impl Default for KidState {
    fn default() -> Self {
        Self {
            room: 1,
            x: SCRN_LEFT + ANGLE + 7,
            y: FLOOR_Y[1],
            block_x: 0,
            block_y: 0,
            vel_x: 0,
            vel_y: 0,
            face: Direction::Right,
            posn: 15,
            seq_ptr: seq_entrypoint(SEQ_STAND).unwrap_or(0),
            action: 0,
            alive: true,
            hp: 3,
            max_hp: 3,
            has_sword: false,
            sword_drawn: 0,
            offguard: false,
            repeat: 1,
            stunned: 0,
            weightless: 0,
            rjump_flag: 0,
            cut_timer: 0,
            jar_dir: 0,
            pending_potion: None,
            went_upstairs: false,
            inverted: false,
            smashed_mirror: false,
            dropped_out: false,
            heroic: false,
            hit_star_ticks: 0,
            flash_rgb: None,
            flash_ticks: 0,
            alert_guard_sound: false,
            last_cut_dir: None,
            level3_milestone_hit: false,
            level12_steal_sword_hit: false,
            row_changed: false,
            frame: get_frame_def(0, 15),
            im_height: 36,
            fchar_x: 0,
            fchar_y: FLOOR_Y[1],
            left_ej: SCRN_LEFT,
            right_ej: SCRN_LEFT + 7,
            top_ej: 0,
            cd_left_ej: SCRN_LEFT,
            cd_right_ej: SCRN_LEFT + 7,
            left_block: 0,
            right_block: 0,
            top_block: 0,
            bottom_block: 0,
            block_y_last: 0,
            cd_last: [0; 10],
            sn_last: [0xFF; 10],
            cd_this: [0; 10],
            sn_this: [0xFF; 10],
            cd_columns: [0; ROOM_COLS],
            cd_above: [0; 10],
            sn_above: [0xFF; 10],
            cd_below: [0; 10],
            sn_below: [0xFF; 10],
            ctrl: ControlFlags::default(),
        }
    }
}

/// Pure coordinate helpers from `TABLES.S` & `CTRLSUBS.S`.
#[inline]
pub const fn block_edge(bx: i16) -> i16 {
    SCRN_LEFT + bx * 14
}

#[inline]
pub const fn get_block_x(x: i16) -> i16 {
    (x - SCRN_LEFT).div_euclid(14)
}

#[inline]
pub const fn get_block_xp(x: i16) -> i16 {
    get_block_x(x - ANGLE)
}

#[inline]
pub const fn get_pixel_xp(x: i16) -> i16 {
    (x - ANGLE - SCRN_LEFT).rem_euclid(14)
}

/// SETUPCHAR (CTRLSUBS.S:807–839). The odd-pixel flag applies after
/// converting the character's 140-unit coordinate to the 280-pixel screen.
#[inline]
pub(crate) fn frame_screen_x(x: i16, face: Direction, frame: FrameDef) -> i16 {
    let x140 = add_dir_x(x, face, i16::from(frame.dx));
    let odd = (face == Direction::Left) == (frame.check & F_ODD_X != 0);
    (x140 - SCRN_LEFT) * 2 + i16::from(odd)
}

/// GETBASEX (CTRLSUBS.S:329–340) uses the last frame loaded by GETFRAMEINFO.
#[inline]
pub(crate) fn frame_base_x(x: i16, face: Direction, frame: FrameDef) -> i16 {
    add_dir_x(x, face, i16::from(frame.dx) - i16::from(frame.footmark()))
}

/// GETDIST1 (CTRLSUBS.S:514-528), measured forward from the supplied base.
#[inline]
pub(crate) const fn dist_to_eob_from(x: i16, face: Direction) -> i16 {
    let pix = get_pixel_xp(x);
    match face {
        Direction::Left => pix,
        Direction::Right => 13 - pix,
    }
}

#[inline]
pub fn get_block_y(y: i16) -> i16 {
    if y < BLOCK_TOP[1] {
        -1
    } else if y < BLOCK_TOP[2] {
        0
    } else if y < BLOCK_TOP[3] {
        1
    } else if y < BLOCK_TOP[4] {
        2
    } else {
        3
    }
}

#[inline]
pub const fn floor_y_for(by: i16) -> i16 {
    let idx = by + 1;
    if idx < 0 {
        FLOOR_Y[0]
    } else if idx >= 5 {
        FLOOR_Y[4]
    } else {
        FLOOR_Y[idx as usize]
    }
}

#[inline]
pub const fn add_dir_x(x: i16, face: Direction, delta: i16) -> i16 {
    match face {
        Direction::Right => x + delta,
        Direction::Left => x - delta,
    }
}

#[inline]
pub const fn dir_step(face: Direction) -> i16 {
    match face {
        Direction::Right => 1,
        Direction::Left => -1,
    }
}

#[inline]
pub const fn is_space(obj: u8) -> bool {
    obj == SPACE || obj == PILLARTOP || obj == PANELWOF || obj == BLOCK || obj >= ARCHTOP1
}

#[inline]
pub const fn barrier_code(obj: u8) -> u8 {
    match obj {
        PANELWIF | PANELWOF | GATE => 1,
        MIRROR | SLICER => 3,
        BLOCK => 4,
        _ => 0,
    }
}

#[inline]
pub const fn is_wall(obj: u8, face: Direction) -> bool {
    if obj == BLOCK {
        return true;
    }
    matches!(face, Direction::Left) && (obj == PANELWIF || obj == PANELWOF)
}

pub fn rdblock(bp: &Blueprint, mut room: u8, mut bx: i16, mut by: i16) -> BlockHit {
    for _ in 0..8 {
        if bx < 0 {
            bx += ROOM_COLS as i16;
            room = adj_room(bp, room, 0);
        } else if bx >= ROOM_COLS as i16 {
            bx -= ROOM_COLS as i16;
            room = adj_room(bp, room, 1);
        } else if by < 0 {
            by += ROOM_ROWS as i16;
            room = adj_room(bp, room, 2);
        } else if by >= ROOM_ROWS as i16 {
            by -= ROOM_ROWS as i16;
            room = adj_room(bp, room, 3);
        } else {
            break;
        }
    }

    if room == 0 || usize::from(room) > NUM_ROOMS || !(0..10).contains(&bx) || !(0..3).contains(&by)
    {
        return BlockHit {
            obj_id: BLOCK,
            spec: 0,
            room: 0,
            bx: bx.clamp(0, 9),
            by: by.clamp(0, 2),
        };
    }

    let tile_idx = (by as usize) * ROOM_COLS + (bx as usize);
    let (obj_id, spec) = bp.tile(room, tile_idx).unwrap_or((BLOCK, 0));
    BlockHit {
        obj_id,
        spec,
        room,
        bx,
        by,
    }
}

#[inline]
fn adj_room(bp: &Blueprint, room: u8, dir: u8) -> u8 {
    if room == 0 || usize::from(room) > NUM_ROOMS {
        return 0;
    }
    let links = bp.room_links[usize::from(room) - 1];
    match dir {
        0 => links.left,
        1 => links.right,
        2 => links.up,
        _ => links.down,
    }
}

impl KidState {
    /// Initializes Kid at the level's starting room & block (`STARTKID` in `SUBS.S:1476-1603`).
    pub fn spawn_for_level(
        bp: &mut Blueprint,
        level_num: u8,
        orig_strength: u8,
        level3_milestone: bool,
        ch_tables: &[Option<&ImageTable>],
        mover: &mut MoverState,
        audio: &mut AudioQueue,
    ) -> Self {
        let mut kid = Self::default();

        // `SUBS.S:1477-1500`: Level 3 milestone checkpoint (past 1st gate)
        let (start_scrn, start_blk, start_face_raw) = if level_num == 3 && level3_milestone {
            bp.set_tile(7, 4, SPACE, 0);
            (2u8, 6u8, 0xFFu8)
        } else {
            (bp.kid_start_scrn, bp.kid_start_block, bp.kid_start_face)
        };

        kid.room = start_scrn.clamp(1, NUM_ROOMS as u8);
        let blk = start_blk.min(29);
        kid.block_x = i16::from(blk % 10);
        kid.block_y = i16::from(blk / 10);
        kid.x = block_edge(kid.block_x) + ANGLE + 7;
        kid.y = floor_y_for(kid.block_y);

        // `SUBS.S:1516-1518`: CharFace = KidStartFace ^ $FF (flipped back by `SEQ_TURN` on normal levels!)
        let char_face = start_face_raw ^ 0xFF;
        kid.face = if (char_face & 0x80) != 0 {
            Direction::Left
        } else {
            Direction::Right
        };

        kid.alive = true;
        kid.max_hp = if level_num == 0 {
            4
        } else {
            orig_strength.clamp(3, MAX_MAX_HP)
        };
        kid.hp = kid.max_hp;
        kid.has_sword = level_num != 1;
        kid.sword_drawn = 0;

        // `TOPCTRL.S:355, 1361-1378` (`entrance`): slam entrance exit door shut behind Kid
        mover.close_exit(bp, kid.room);

        // `SUBS.S` lines 1540-1545: Level 1 slams entrance gate in Room 5 shut!
        if level_num == 1 {
            mover.push_pp(bp, 5, 2, audio);
        }

        // `SUBS.S:1531-1561`: Level 1 drops in (`stepfall`), Level 13 runs in (`running`),
        // all other levels start in `turn` (which executes `OP_ABOUTFACE` to face `KidStartFace`).
        let start_seq = match level_num {
            1 => SEQ_STEPFALL,
            13 => SEQ_RUNNING,
            _ => SEQ_TURN,
        };
        kid.jump_seq(start_seq);
        kid.anim_char(audio);

        // `SUBS.S:1589-1603`: Level 7 falling start — cut down from Room 17 into room below
        if level_num == 7 && kid.room == 17 {
            let below = adj_room(bp, 17, 3);
            if below != 0 {
                kid.room = below;
                kid.block_y -= 3;
                kid.y -= 189;
            }
        }

        kid.setup_char();
        kid.reread_blocks();
        kid.get_edges(ch_tables);
        kid.reset_cd_buffers();
        kid
    }

    pub fn reset_cd_buffers(&mut self) {
        self.block_y_last = self.block_y;
        self.sn_last.fill(0xFF);
        self.sn_this.fill(0xFF);
        self.sn_above.fill(0xFF);
        self.sn_below.fill(0xFF);
        self.cd_last.fill(0);
        self.cd_this.fill(0);
        self.cd_above.fill(0);
        self.cd_below.fill(0);
    }

    pub fn jump_seq(&mut self, seq_id: u8) {
        if let Some(off) = seq_entrypoint(seq_id) {
            self.seq_ptr = off;
        }
    }

    #[inline]
    fn read_seq_byte(&mut self) -> u8 {
        let idx = usize::from(self.seq_ptr);
        if idx < SEQ_BYTES.len() {
            self.seq_ptr += 1;
            SEQ_BYTES[idx]
        } else {
            15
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
                OP_UP => {
                    self.block_y -= 1;
                    self.row_changed = true;
                }
                OP_DOWN => {
                    self.block_y += 1;
                    self.row_changed = true;
                }
                OP_ACT => self.action = self.read_seq_byte(),
                OP_SETFALL => {
                    let vx = self.read_seq_byte() as i8;
                    let vy = self.read_seq_byte() as i8;
                    self.vel_x = i16::from(vx);
                    self.vel_y = i16::from(vy);
                }
                OP_IFWTLESS => {
                    let lo = self.read_seq_byte();
                    let hi = self.read_seq_byte();
                    if self.weightless != 0 {
                        self.seq_ptr = u16::from_le_bytes([lo, hi]);
                    }
                }
                OP_DIE => {}
                OP_JARU => self.jar_dir = 1,
                OP_JARD => self.jar_dir = -1,
                OP_NEXTLEVEL => self.went_upstairs = true,
                OP_EFFECT => {
                    let fx = self.read_seq_byte();
                    if fx == 1 {
                        self.apply_potion_effect(audio);
                    }
                }
                OP_TAP => {
                    self.alert_guard_sound |= crate::anim::apply_tap(self.read_seq_byte(), audio);
                }
                frame_id => {
                    self.posn = frame_id;
                    self.frame = get_frame_def(0, frame_id);
                    return;
                }
            }
        }
    }

    fn apply_potion_effect(&mut self, audio: &mut AudioQueue) {
        let Some(pot) = self.pending_potion.take() else {
            return;
        };
        match pot {
            1 => {
                // Healing potion (+1 HP, orange flash, `s_ShortPot`, `MISC.S:283-294`)
                if self.hp == self.max_hp {
                    return;
                }
                self.hp = (self.hp + 1).min(self.max_hp);
                self.flash_rgb = Some([255, 110, 0]);
                self.flash_ticks = 2;
                audio.cue_song(SoundId::ShortPotionMusic, 25);
            }
            2 => {
                // Life potion (+1 max HP, full heal, orange flash, `s_Potion`, `MISC.S:296-310`)
                self.max_hp = (self.max_hp + 1).min(MAX_MAX_HP);
                self.hp = self.max_hp;
                self.flash_rgb = Some([255, 110, 0]);
                self.flash_ticks = 5;
                audio.cue_song(SoundId::LifePotionMusic, 25);
            }
            3 => {
                // Featherfall potion (`wtlesstimer = 200`, `MISC.S:313-322`)
                self.weightless = 200;
                audio.cue_song(SoundId::ShortPotionMusic, 25);
            }
            4 => {
                // Upside-down potion (`INVERTY`, Level 9, `MISC.S:324-334`)
                self.inverted = !self.inverted;
                audio.push(SoundId::PotionDrink);
            }
            5 => {
                // Hurt / poison potion (-1 HP, `Splat`, red flash, `MISC.S:337-344`)
                self.hp = self.hp.saturating_sub(1);
                self.flash_rgb = Some([210, 20, 20]);
                self.flash_ticks = 2;
                self.hit_star_ticks = 3;
                audio.push(SoundId::Splat);
                if self.hp == 0 {
                    self.alive = false;
                    self.inverted = false;
                }
            }
            _ => {}
        }
    }

    #[inline]
    pub fn base_x(&self) -> i16 {
        frame_base_x(self.x, self.face, self.frame)
    }

    #[inline]
    pub fn dist_to_eob(&self) -> i16 {
        dist_to_eob_from(self.base_x(), self.face)
    }

    /// Forward signed distance from Kid to Guard (`GETOPDIST`, `CTRLSUBS.S:2050-2102`).
    pub fn dist_to_guard(&self, guard: &GuardState) -> i16 {
        if !guard.active || !guard.alive || guard.room != self.room {
            return 127;
        }
        self.face.opponent_distance(self.x, guard.x, guard.face)
    }

    pub fn reread_blocks(&mut self) {
        self.frame = get_frame_def(0, self.posn);
        self.block_x = get_block_xp(self.base_x());
    }

    pub fn setup_char(&mut self) {
        self.frame = get_frame_def(0, self.posn);
        self.fchar_x = frame_screen_x(self.x, self.face, self.frame);
        self.fchar_y = self.y + i16::from(self.frame.dy);
    }

    pub fn get_edges(&mut self, ch_tables: &[Option<&ImageTable>]) {
        let edges = CharacterEdges::new(self.frame, self.fchar_x, self.face, ch_tables);
        self.left_ej = edges.left;
        self.right_ej = edges.right;
        self.cd_left_ej = edges.cd_left;
        self.cd_right_ej = edges.cd_right;
        self.im_height = edges.height;
        self.top_ej = edges.top(self.fchar_y);
        self.top_block = get_block_y(self.top_ej);
        self.bottom_block = get_block_y(self.fchar_y);
        self.left_block = get_block_x(self.left_ej);
        self.right_block = get_block_x(self.right_ej);
    }

    /// Standalone Kid tick. The engine runs combat between these two phases.
    #[allow(clippy::too_many_arguments)]
    pub fn tick(
        &mut self,
        bp: &mut Blueprint,
        level_num: u8,
        bridge_active: bool,
        input: InputState,
        guard: &mut GuardState,
        enemy_alert: u8,
        mover: &mut MoverState,
        ch_tables: &[Option<&ImageTable>],
        audio: &mut AudioQueue,
    ) -> bool {
        self.advance(
            bp,
            level_num,
            bridge_active,
            input,
            guard,
            enemy_alert,
            mover,
            ch_tables,
            audio,
        );
        self.cut_check(bp, level_num, ch_tables)
    }

    /// `DoKid` leaves both fighters in the same room until strikes have resolved.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn advance(
        &mut self,
        bp: &mut Blueprint,
        level_num: u8,
        bridge_active: bool,
        input: InputState,
        guard: &mut GuardState,
        enemy_alert: u8,
        mover: &mut MoverState,
        ch_tables: &[Option<&ImageTable>],
        audio: &mut AudioQueue,
    ) {
        self.reread_blocks();
        self.jar_dir = 0;
        self.smashed_mirror = false;
        self.alert_guard_sound = false;
        self.row_changed = false;
        self.last_cut_dir = None;
        self.level3_milestone_hit = false;
        self.level12_steal_sword_hit = false;

        if self.stunned > 0 {
            self.stunned -= 1;
        }
        if self.weightless > 0 {
            self.weightless -= 1;
        }
        if self.hit_star_ticks > 0 {
            self.hit_star_ticks -= 1;
        }
        if self.flash_ticks > 0 {
            self.flash_ticks -= 1;
            if self.flash_ticks == 0 {
                self.flash_rgb = None;
            }
        }

        let prev_sword_drawn = self.sword_drawn;
        let prev_action = self.action;
        let prev_posn = self.posn;

        self.ctrl.update_from_input(input);
        self.gen_ctrl(bp, guard, enemy_alert, ch_tables, audio);

        if self.room == 0 {
            return;
        }

        self.anim_char(audio);
        if prev_sword_drawn != 2 && self.sword_drawn == 2 {
            audio.push(SoundId::DrawSword);
        }
        if prev_action != 6 && self.action == 6 {
            audio.push(SoundId::GrabLedge);
        }
        if prev_posn != 153 && self.posn == 153 {
            audio.push(SoundId::SwordSwing);
        }
        if self.row_changed {
            mover.trigger_slicers_on_row(bp, self.room, self.block_y);
        }
        self.gravity();
        self.add_fall();

        self.setup_char();
        self.reread_blocks();
        self.get_edges(ch_tables);

        // `FIRSTGUARD` (`MISC.S:191-218`): prevent unarmed/sheathed Kid from running past an en-garde guard
        self.first_guard(guard, enemy_alert, audio);

        let (coll_l, coll_r) = self.check_barr(bp);
        self.handle_collisions(bp, coll_l, coll_r, ch_tables, audio);
        self.check_gate(bp, ch_tables, audio);

        self.check_floor(bp, level_num, bridge_active, mover, ch_tables, audio);
        self.check_press(bp, mover, audio);
        self.check_spikes(bp, mover, audio);
        self.check_impale(bp, mover, audio);
        self.check_slice(bp, audio);

        // Jar loose floors above/below on heavy jumps/landings (`OP_JARU`/`OP_JARD`, `TOPCTRL.S:1284`)
        if self.jar_dir == 1 {
            if self.block_y > 0 {
                mover.shake_row(bp, level_num, self.room, (self.block_y - 1) as u8);
            } else {
                let above_room = adj_room(bp, self.room, 2);
                if above_room != 0 {
                    mover.shake_row(bp, level_num, above_room, 2);
                }
            }
        } else if self.jar_dir == -1 && (0..3).contains(&self.block_y) {
            mover.shake_row(bp, level_num, self.room, self.block_y as u8);
        }

        if self.alert_guard_sound {
            guard.alert_heard = true;
        }

        self.reread_blocks();
    }

    /// `FIRSTGUARD` (`MISC.S:191-218`): bumps unarmed/sheathed Kid if trying to sprint/jump through a Guard.
    fn first_guard(&mut self, guard: &GuardState, enemy_alert: u8, audio: &mut AudioQueue) {
        if !self.alive
            || enemy_alert < 2
            || self.sword_drawn != 0
            || !guard.active
            || !guard.alive
            || guard.sword == 0
            || guard.action >= 2
            || self.face == guard.face
        {
            return;
        }
        let dist = self.dist_to_guard(guard);
        if (-15..0).contains(&dist) {
            self.y = floor_y_for(self.block_y);
            self.vel_y = 0;
            self.jump_seq(SEQ_BUMP);
            self.anim_char(audio);
        }
    }

    fn gravity(&mut self) {
        if self.action != 4 {
            return;
        }
        if self.weightless != 0 {
            self.vel_y = (self.vel_y + 1).min(4);
        } else {
            self.vel_y = (self.vel_y + ACCEL_GRAVITY).min(TERM_VELOCITY);
        }
    }

    fn add_fall(&mut self) {
        self.y += self.vel_y;
        if self.action == 4 {
            self.x = add_dir_x(self.x, self.face, self.vel_x);
            self.reread_blocks();
        }
    }

    fn get_underft(&self, bp: &Blueprint) -> BlockHit {
        rdblock(bp, self.room, self.block_x, self.block_y)
    }

    fn get_infront(&self, bp: &Blueprint) -> BlockHit {
        rdblock(
            bp,
            self.room,
            self.block_x + dir_step(self.face),
            self.block_y,
        )
    }

    fn get_behind(&self, bp: &Blueprint) -> BlockHit {
        rdblock(
            bp,
            self.room,
            self.block_x - dir_step(self.face),
            self.block_y,
        )
    }

    fn get_above(&self, bp: &Blueprint) -> BlockHit {
        rdblock(bp, self.room, self.block_x, self.block_y - 1)
    }

    fn get_above_inf(&self, bp: &Blueprint) -> BlockHit {
        rdblock(
            bp,
            self.room,
            self.block_x + dir_step(self.face),
            self.block_y - 1,
        )
    }

    fn get_above_beh(&self, bp: &Blueprint) -> BlockHit {
        rdblock(
            bp,
            self.room,
            self.block_x - dir_step(self.face),
            self.block_y - 1,
        )
    }

    fn check_ledge(&self, clear_above: u8, ledge_hit: BlockHit) -> bool {
        if clear_above == BLOCK {
            return false;
        }
        if clear_above == PANELWOF && matches!(self.face, Direction::Right) {
            return false;
        }
        if !is_space(clear_above) {
            return false;
        }
        if ledge_hit.obj_id == LOOSE && (ledge_hit.spec & 0x80) != 0 {
            return false;
        }
        if ledge_hit.obj_id == PANELWIF && matches!(self.face, Direction::Left) {
            return false;
        }
        !is_space(ledge_hit.obj_id)
    }

    fn is_gate_open(&self, spec: u8) -> bool {
        gate_is_open(spec, self.im_height)
    }

    // -----------------------------------------------------------------------
    // `GENCTRL` & `FightCtrl` (`CTRL.S`)
    // -----------------------------------------------------------------------
    /// SHADCTRL sends ShadProg5's fresh joystick state through GENCTRL.
    /// Only the unarmed movement and pickup decisions are shared. The
    /// Shadow animates separately and POTIONEFFECT ignores it (MISC.S:257–259).
    pub(crate) fn control_thief(
        shadow: &mut GuardState,
        input: InputState,
        bp: &mut Blueprint,
        ch_tables: &[Option<&ImageTable>],
        audio: &mut AudioQueue,
    ) {
        let mut actor = Self {
            room: shadow.room,
            x: shadow.x,
            y: shadow.y,
            block_x: shadow.block_x,
            block_y: shadow.block_y,
            face: shadow.face,
            posn: shadow.posn,
            seq_ptr: shadow.seq_ptr,
            action: shadow.action,
            frame: shadow.frame,
            ..Self::default()
        };
        actor.ctrl.update_from_input(input);
        actor.gen_ctrl(bp, shadow, 0, ch_tables, audio);
        shadow.x = actor.x;
        shadow.seq_ptr = actor.seq_ptr;
    }

    fn gen_ctrl(
        &mut self,
        bp: &mut Blueprint,
        guard: &mut GuardState,
        enemy_alert: u8,
        ch_tables: &[Option<&ImageTable>],
        audio: &mut AudioQueue,
    ) {
        if !self.alive {
            if matches!(self.posn, 15 | 166 | 158 | 171 | 191..=205) {
                self.jump_seq(SEQ_DROPDEAD);
            }
            return;
        }

        if self.action == 4 || self.action == 5 {
            self.ctrl.clear_all_dirs();
            return;
        }

        if self.sword_drawn == 2 {
            self.fight_ctrl(bp, guard, enemy_alert, audio);
            return;
        }

        match self.posn {
            15 | 50..=52 => self.ctrl_standing(bp, guard, enemy_alert, ch_tables, audio),
            48 => self.ctrl_turning(),
            1..=3 => self.ctrl_starting(),
            67..=69 => self.ctrl_stjumpup(),
            4..=14 => self.ctrl_running(bp),
            87..=99 => self.ctrl_hanging(bp),
            109 => self.ctrl_crouching(bp, ch_tables, audio),
            _ => {}
        }
    }

    /// `FightCtrl` (`CTRL.S` lines 759-1025).
    fn fight_ctrl(
        &mut self,
        bp: &mut Blueprint,
        guard: &mut GuardState,
        enemy_alert: u8,
        audio: &mut AudioQueue,
    ) {
        if self.action >= 2 {
            return;
        }

        let under = self.get_underft(bp).obj_id;
        let dist = self.dist_to_guard(guard);

        // Sheathe sword automatically if enemy is gone / dead / far out of range
        if (under != LOOSE && enemy_alert < 2) || (SWORD_THRES..128).contains(&dist) {
            self.heroic = false;
            if self.posn == 171 {
                self.sword_drawn = 0;
                self.jump_seq(SEQ_RESHEATHE);
            }
            return;
        }

        // Turn en garde if opponent got behind us
        if dist < -4 && matches!(self.posn, 158 | 170 | 171) {
            self.jump_seq(SEQ_TURNENGARDE);
            return;
        }

        // Successful block -> Shift to counter-strike, else auto retreat
        if self.posn == 161 {
            if self.ctrl.clr_btn {
                self.ctrl.consume(InputState::ACTION);
                guard.gd_timer = GD_PATIENCE;
                self.jump_seq(SEQ_BLOCKTOSTRIKE);
            } else {
                self.jump_seq(SEQ_RETREAT);
            }
            return;
        }

        // Strike (`DoStrike`)
        if self.ctrl.clr_btn {
            let can_strike = matches!(self.posn, 157 | 158 | 170 | 171 | 165);
            let can_counter = matches!(self.posn, 150 | 161);
            if can_strike || can_counter {
                self.ctrl.consume(InputState::ACTION);
                guard.gd_timer = GD_PATIENCE;
                self.jump_seq(if can_counter {
                    SEQ_BLOCKTOSTRIKE
                } else {
                    SEQ_FASTSTRIKE
                });
                return;
            }
        }

        // Down -> put away sword (`fastsheathe`, `CTRL.S:862-869` grants `graceperiod = 9`)
        if self.ctrl.clr_down && matches!(self.posn, 158 | 170 | 171) {
            self.ctrl.consume(InputState::DOWN);
            self.sword_drawn = 0;
            self.offguard = true;
            self.heroic = false;
            guard.refract = guard.refract.max(9);
            self.jump_seq(SEQ_FASTSHEATHE);
            return;
        }

        let (_, clr_f, clr_b) = self.ctrl.oriented_x(self.face);

        // Up -> Block (`DoBlock`, `CTRL.S:928-944` includes 1-frame-late forgiveness when `guard.posn == 153`)
        if self.ctrl.clr_up {
            if self.posn == 167 {
                self.ctrl.consume(InputState::UP);
                self.jump_seq(SEQ_STRIKEBLOCK);
                return;
            }
            if matches!(self.posn, 158 | 170 | 171 | 168 | 165) {
                if dist < BLOCK_THRES && guard.posn == 168 {
                    return; // 1 frame too early, wait 1 frame
                }
                self.ctrl.consume(InputState::UP);
                self.jump_seq(SEQ_READYBLOCK);
                if dist < BLOCK_THRES && guard.posn == 153 {
                    self.anim_char(audio); // 1 frame late forgiveness
                }
                return;
            }
        }

        // Forward -> FastAdvance
        if clr_f && matches!(self.posn, 158 | 170 | 171) {
            self.ctrl.consume_fwd(self.face);
            self.jump_seq(SEQ_FASTADVANCE);
            return;
        }

        // Back -> Retreat
        if clr_b && matches!(self.posn, 158 | 170 | 171) {
            self.ctrl.consume_back(self.face);
            self.jump_seq(SEQ_RETREAT);
        }
    }

    fn ctrl_standing(
        &mut self,
        bp: &mut Blueprint,
        guard: &GuardState,
        enemy_alert: u8,
        ch_tables: &[Option<&ImageTable>],
        audio: &mut AudioQueue,
    ) {
        // Standing requires a live press. Once stooping, frame 109 only needs
        // the unused press, so a one-tick tap can still complete the pickup.
        if self.ctrl.clr_btn && self.ctrl.btn && self.try_pickup(bp, ch_tables, audio) {
            return;
        }

        // CTRL.S standing: after sheathing, the button allows the normal
        // danger check again. Both paths require a clear approach and range.
        if self.has_sword && (!self.offguard || self.ctrl.btn) {
            let dist = self.dist_to_guard(guard);
            if enemy_alert >= 2 && (-10..SWORD_THRES).contains(&dist) {
                self.heroic = true;
                if (-6..0).contains(&dist) {
                    self.do_turn_or_draw(guard, enemy_alert);
                    return;
                }
                let shadow_landing =
                    guard.char_id == 1 && (guard.action == 3 || (107..=117).contains(&guard.posn));
                if !shadow_landing {
                    self.do_engarde();
                    return;
                }
            }
            self.offguard = false;
        }

        let (jx, clr_f, clr_b) = self.ctrl.oriented_x(self.face);

        if self.ctrl.btn {
            if clr_b {
                self.do_turn_or_draw(guard, enemy_alert);
            } else if self.ctrl.clr_up {
                self.ctrl_standing_up(bp, ch_tables, jx);
            } else if self.ctrl.clr_down {
                self.ctrl_standing_down(bp);
            } else if jx < 0 && clr_f {
                self.do_step_fwd(bp, ch_tables);
            }
            return;
        }

        if clr_f {
            self.do_start_run(bp, ch_tables);
        } else if clr_b {
            self.do_turn_or_draw(guard, enemy_alert);
        } else if self.ctrl.clr_up {
            self.ctrl_standing_up(bp, ch_tables, jx);
        } else if self.ctrl.clr_down {
            self.ctrl_standing_down(bp);
        } else if jx < 0 {
            self.do_start_run(bp, ch_tables);
        }
    }

    fn ctrl_standing_up(&mut self, bp: &Blueprint, ch_tables: &[Option<&ImageTable>], jx: i8) {
        // Check open exit stairs (`CTRL.S` lines 1152-1168)
        for hit in [
            self.get_underft(bp),
            self.get_behind(bp),
            self.get_infront(bp),
        ] {
            if hit.obj_id == EXIT && (hit.spec >> 2) >= STAIR_THRES {
                self.x = block_edge(hit.bx) + 10;
                self.face = Direction::Left;
                self.jump_seq(SEQ_CLIMBSTAIRS);
                return;
            }
        }

        if jx < 0 {
            self.do_stand_jump();
        } else {
            self.do_jump_up(bp, ch_tables);
        }
    }

    fn ctrl_standing_down(&mut self, bp: &Blueprint) {
        self.ctrl.consume(InputState::DOWN);

        if is_space(self.get_infront(bp).obj_id) && self.dist_to_eob() < STEP_OFF_FWD {
            self.x = add_dir_x(self.x, self.face, 5);
            self.reread_blocks();
            return;
        }

        let beh = self.get_behind(bp);
        if is_space(beh.obj_id) && self.dist_to_eob() >= STEP_OFF_BACK {
            let under = self.get_underft(bp);
            if self.check_ledge(beh.obj_id, under) {
                let blocked_gate = matches!(self.face, Direction::Left)
                    && under.obj_id == GATE
                    && (under.spec >> 2) < GCLIMB_THRES;
                if !blocked_gate {
                    let d = self.dist_to_eob() - 9;
                    self.x = add_dir_x(self.x, self.face, d);
                    self.jump_seq(SEQ_CLIMBDOWN);
                    return;
                }
            }
        }

        self.do_crouch();
    }

    fn do_crouch(&mut self) {
        self.jump_seq(SEQ_STOOP);
        self.ctrl.clear_all_dirs();
        self.ctrl.consume(InputState::DOWN);
    }

    fn ctrl_crouching(
        &mut self,
        bp: &mut Blueprint,
        ch_tables: &[Option<&ImageTable>],
        audio: &mut AudioQueue,
    ) {
        if self.ctrl.clr_btn && self.try_pickup(bp, ch_tables, audio) {
            return;
        }
        let (_jx, clr_f, _clr_b) = self.ctrl.oriented_x(self.face);
        if self.ctrl.raw_y != 1 {
            self.jump_seq(SEQ_STANDUP);
        } else if clr_f {
            self.ctrl.consume_fwd(self.face);
            self.jump_seq(SEQ_CRAWL);
        }
    }

    /// `TryPickup` & `PickItUp` (`CTRL.S` lines 2094-2163).
    fn try_pickup(
        &mut self,
        bp: &mut Blueprint,
        ch_tables: &[Option<&ImageTable>],
        audio: &mut AudioQueue,
    ) -> bool {
        let under = self.get_underft(bp);
        if matches!(under.obj_id, FLASK | SWORD) {
            if is_space(self.get_behind(bp).obj_id) {
                return false;
            }
            self.x = add_dir_x(self.x, self.face, -14);
            self.reread_blocks();
        }

        let inf = self.get_infront(bp);
        if !matches!(inf.obj_id, FLASK | SWORD) {
            return false;
        }

        if self.posn != 109 {
            // Align & crouch first; keep `clr_btn = true` so crouch frame 109 completes pickup automatically!
            let (dist, kind, _) = self.get_fwd_dist(bp, ch_tables);
            if kind != 2 {
                self.x = add_dir_x(self.x, self.face, dist);
            }
            if matches!(self.face, Direction::Right) {
                self.x = add_dir_x(self.x, self.face, -2);
            }
            self.do_crouch();
            return true;
        }

        // Crouched right in front of item -> pick up & consume `clr_btn` (`REMOVEOBJ` in `SUBS.S:1418`)!
        self.ctrl.consume(InputState::ACTION);
        let loc = (inf.by * 10 + inf.bx) as usize;
        bp.set_tile(inf.room, loc, FLOOR, 0);

        if inf.obj_id == SWORD {
            self.has_sword = true;
            self.flash_rgb = Some([255, 255, 255]);
            self.flash_ticks = 3;
            audio.cue_song(SoundId::SwordPickupMusic, 25);
            self.jump_seq(SEQ_PICKUPSWORD);
        } else {
            self.pending_potion = Some(inf.spec >> 5);
            self.jump_seq(SEQ_DRINKPOTION);
        }
        true
    }

    fn do_engarde(&mut self) {
        self.ctrl.clear_all_dirs();
        self.ctrl.consume_fwd(self.face);
        self.ctrl.consume(InputState::ACTION);
        self.sword_drawn = 2;
        self.offguard = false;
        self.jump_seq(SEQ_ENGARDE);
    }

    fn ctrl_starting(&mut self) {
        let (jx, _, _) = self.ctrl.oriented_x(self.face);
        if self.ctrl.raw_y < 0 && jx < 0 {
            self.do_stand_jump();
        }
    }

    fn ctrl_stjumpup(&mut self) {
        let (jx, clr_f, _) = self.ctrl.oriented_x(self.face);
        if jx < 0 || clr_f {
            self.do_stand_jump();
        }
    }

    fn ctrl_turning(&mut self) {
        let (jx, _, _) = self.ctrl.oriented_x(self.face);
        if !self.ctrl.btn && jx < 0 && self.ctrl.raw_y >= 0 {
            self.jump_seq(SEQ_TURNRUN);
        }
    }

    fn ctrl_running(&mut self, bp: &Blueprint) {
        let (jx, _, _) = self.ctrl.oriented_x(self.face);
        if jx == 0 {
            if self.posn == 7 || self.posn == 11 {
                self.ctrl.clear_all_dirs();
                self.ctrl.consume_fwd(self.face);
                self.jump_seq(SEQ_RUNSTOP);
            }
        } else if jx > 0 {
            self.ctrl.clear_all_dirs();
            self.ctrl.consume_back(self.face);
            self.jump_seq(SEQ_RUNTURN);
        } else if self.ctrl.raw_y < 0 {
            if self.ctrl.clr_up {
                self.do_run_jump(bp);
            }
        } else if self.ctrl.clr_down {
            self.ctrl.consume(InputState::DOWN);
            self.jump_seq(SEQ_RDIVEROLL);
        }
    }

    fn ctrl_hanging(&mut self, bp: &Blueprint) {
        if self.stunned == 0 && self.ctrl.raw_y < 0 {
            self.ctrl.clear_all_dirs();
            self.ctrl.consume(InputState::UP | InputState::ACTION);
            let above = self.get_above(bp);
            let fail = match above.obj_id {
                MIRROR | SLICER => matches!(self.face, Direction::Right),
                GATE => matches!(self.face, Direction::Left) && (above.spec >> 2) < GCLIMB_THRES,
                _ => false,
            };
            self.jump_seq(if fail { SEQ_CLIMBFAIL } else { SEQ_CLIMBUP });
            return;
        }

        if !self.ctrl.btn || is_space(self.get_above(bp).obj_id) {
            self.do_hang_drop(bp);
            return;
        }

        if self.action != 6 {
            let under = self.get_underft(bp).obj_id;
            let sheer = under == BLOCK
                || (matches!(self.face, Direction::Left)
                    && (under == PANELWIF || under == PANELWOF));
            if sheer {
                self.jump_seq(SEQ_HANGSTRAIGHT);
            }
        }
    }

    fn do_hang_drop(&mut self, bp: &Blueprint) {
        self.ctrl.clear_all_dirs();
        self.ctrl.consume(InputState::DOWN);
        let beh = self.get_behind(bp).obj_id;
        let under = self.get_underft(bp).obj_id;
        if is_space(beh) && is_space(under) {
            self.jump_seq(SEQ_HANGFALL);
            return;
        }
        let sheer = under == BLOCK
            || (matches!(self.face, Direction::Left) && (under == PANELWIF || under == PANELWOF));
        if sheer {
            self.x = add_dir_x(self.x, self.face, -7);
        }
        self.jump_seq(SEQ_HANGDROP);
    }

    fn do_start_run(&mut self, bp: &Blueprint, ch_tables: &[Option<&ImageTable>]) {
        let (dist, kind, obj) = self.get_fwd_dist(bp, ch_tables);
        if kind == 1 && obj != SLICER && dist < 8 {
            let (_, clr_f, _) = self.ctrl.oriented_x(self.face);
            if clr_f {
                self.do_step_fwd(bp, ch_tables);
            }
            return;
        }
        self.jump_seq(SEQ_STARTRUN);
    }

    /// `DoTurn` (`CTRL.S:1563-1584`): check footing before turning to draw.
    fn do_turn_or_draw(&mut self, guard: &GuardState, enemy_alert: u8) {
        self.ctrl.clear_all_dirs();
        self.ctrl.consume_back(self.face);
        if self.has_sword
            && enemy_alert >= 2
            && self.dist_to_guard(guard) < 0
            && self.dist_to_eob() >= 2
        {
            self.sword_drawn = 2;
            self.offguard = false;
            self.jump_seq(SEQ_TURNDRAW);
        } else {
            self.jump_seq(SEQ_TURN);
        }
    }

    fn do_stand_jump(&mut self) {
        self.ctrl.consume(InputState::UP);
        self.ctrl.consume_fwd(self.face);
        self.jump_seq(SEQ_STANDJUMP);
    }

    fn do_step_fwd(&mut self, bp: &Blueprint, ch_tables: &[Option<&ImageTable>]) {
        self.ctrl.consume_fwd(self.face);
        self.ctrl.consume(InputState::ACTION);
        let (dist, kind, _) = self.get_fwd_dist(bp, ch_tables);
        if dist == 0 {
            if kind == 1 || self.repeat == 0 {
                self.repeat = 11;
                self.jump_seq(SEQ_STEPFWD1 + 10);
            } else {
                self.repeat = 0;
                self.jump_seq(SEQ_TESTFOOT);
            }
        } else {
            let step = dist.clamp(1, 14) as u8;
            self.repeat = step;
            self.jump_seq(SEQ_STEPFWD1 + step - 1);
        }
    }

    fn do_jump_up(&mut self, bp: &Blueprint, ch_tables: &[Option<&ImageTable>]) {
        self.ctrl.clear_all_dirs();
        self.ctrl.consume(InputState::UP);

        let above = self.get_above(bp);
        let above_inf = self.get_above_inf(bp);
        if self.check_ledge(above.obj_id, above_inf) {
            self.do_jump_hang(bp, ch_tables);
            return;
        }

        let above_beh = self.get_above_beh(bp);
        if self.check_ledge(above_beh.obj_id, above) && self.dist_to_eob() >= JUMP_BACK_THRES {
            if is_space(self.get_behind(bp).obj_id) {
                let d = self.dist_to_eob() - 10;
                self.x = add_dir_x(self.x, self.face, d);
                self.jump_seq(SEQ_JUMPBACKHANG);
                return;
            } else {
                let d = self.dist_to_eob() - 14;
                self.x = add_dir_x(self.x, self.face, d);
                self.reread_blocks();
                self.do_jump_hang(bp, ch_tables);
                return;
            }
        }

        let (dist, kind, _) = self.get_fwd_dist(bp, ch_tables);
        if kind == 1 && dist < 4 {
            self.x = add_dir_x(self.x, self.face, dist - 3);
        }

        let touch_x = self.base_x() + JUMPUP_ANGLE;
        let bx = get_block_x(touch_x);
        let ceil = rdblock(bp, self.room, bx, self.block_y - 1).obj_id;
        if ceil == BLOCK || !is_space(ceil) {
            self.jump_seq(SEQ_JUMPUP);
        } else {
            self.jump_seq(SEQ_HIGHJUMP);
        }
    }

    fn do_jump_hang(&mut self, bp: &Blueprint, ch_tables: &[Option<&ImageTable>]) {
        let d = self.dist_to_eob();
        if d >= 4 {
            self.x = add_dir_x(self.x, self.face, d - 4);
            self.jump_seq(SEQ_JUMPHANG_LONG);
            return;
        }
        let (fdist, kind, _) = self.get_fwd_dist(bp, ch_tables);
        if kind == 1 && fdist < 4 {
            self.x = add_dir_x(self.x, self.face, d - 4);
            self.jump_seq(SEQ_JUMPHANG_LONG);
        } else {
            self.x = add_dir_x(self.x, self.face, d);
            self.jump_seq(SEQ_JUMPHANG_MED);
        }
    }

    fn do_run_jump(&mut self, bp: &Blueprint) {
        if self.posn < 7 {
            return;
        }
        let proj_x = add_dir_x(self.x, self.face, RJ_CHANGE);
        let mut bx = get_block_xp(proj_x);
        let mut blocks_ahead = 0i16;
        let mut found_edge = false;

        while blocks_ahead <= RJ_LOOKAHEAD {
            bx += dir_step(self.face);
            let obj = rdblock(bp, self.room, bx, self.block_y).obj_id;
            if obj == SPIKES || is_space(obj) {
                found_edge = true;
                break;
            }
            blocks_ahead += 1;
        }

        if found_edge {
            let total_dist = dist_to_eob_from(proj_x, self.face) + blocks_ahead * 14;
            let diff = total_dist - RJ_LEAD_DIST;
            if diff >= RJ_MAX_FUJ_FWD {
                return;
            }
            let fudge = if diff < -RJ_MAX_FUJ_BAK { -3 } else { diff };
            self.x = add_dir_x(self.x, self.face, fudge + RJ_CHANGE);
        }

        self.ctrl.clear_all_dirs();
        self.ctrl.consume(InputState::UP);
        self.jump_seq(SEQ_RUNJUMP);
    }

    // -----------------------------------------------------------------------
    // `GETFWDDIST` & `DBarr` (`COLL.S`)
    // -----------------------------------------------------------------------
    fn get_fwd_dist(&mut self, bp: &Blueprint, ch_tables: &[Option<&ImageTable>]) -> (i16, u8, u8) {
        self.reread_blocks();
        self.setup_char();
        self.get_edges(ch_tables);

        let under = self.get_underft(bp);
        if barrier_code(under.obj_id) != 0 {
            let d = self.dbarr(under, self.block_x);
            if d >= 0 {
                if d < 14 {
                    return (d, 1, under.obj_id);
                }
                return (11, 2, under.obj_id);
            }
        }

        let inf_bx = self.block_x + dir_step(self.face);
        let inf = self.get_infront(bp);
        if inf.obj_id == PANELWOF && matches!(self.face, Direction::Right) {
            return (self.dist_to_eob(), 0, inf.obj_id);
        }
        if barrier_code(inf.obj_id) != 0 {
            let d = self.dbarr(inf, inf_bx);
            if d >= 0 {
                if d < 14 {
                    return (d, 1, inf.obj_id);
                }
                return (11, 2, inf.obj_id);
            }
        }

        if inf.obj_id == LOOSE || is_space(inf.obj_id) {
            return (self.dist_to_eob(), 0, inf.obj_id);
        }
        if matches!(inf.obj_id, PRESSPLATE | SWORD | FLASK) {
            let d = self.dist_to_eob();
            if d == 0 {
                return (11, 2, inf.obj_id);
            }
            return (d, 0, inf.obj_id);
        }

        (11, 2, inf.obj_id)
    }

    fn dbarr(&self, hit: BlockHit, bx: i16) -> i16 {
        if hit.obj_id == GATE && self.is_gate_open(hit.spec) {
            return -1;
        }
        let Some((left_bar, right_bar)) = barrier_edges(hit.obj_id, bx) else {
            return -1;
        };
        match self.face {
            Direction::Right => left_bar - self.cd_right_ej,
            Direction::Left => self.cd_left_ej - right_bar,
        }
    }

    // -----------------------------------------------------------------------
    // `CHECKBARR` & `COLLISIONS` (`COLL.S`)
    // -----------------------------------------------------------------------
    fn check_barr(&mut self, bp: &Blueprint) -> (Option<usize>, Option<usize>) {
        if self.action == 7 {
            return (None, None);
        }

        let by_this = self.block_y;
        self.init_cd_bufs(by_this);
        self.block_y_last = by_this;

        let end_range = (get_block_xp(self.cd_right_ej) + 2).min(11);
        let beg_range = get_block_xp(self.cd_left_ej) - 1;

        self.fill_cdata(bp, beg_range, end_range, by_this, 0);
        self.fill_cdata(bp, beg_range, end_range, by_this + 1, 1);
        self.fill_cdata(bp, beg_range, end_range, by_this - 1, -1);

        let mut collide_l = None;
        let mut collide_r = None;

        for x in (0..10).rev() {
            let sn = self.sn_this[x];
            if sn == 0xFF || sn != self.sn_last[x] {
                continue;
            }
            // `COLL.S:151-180`: nybble transition 0 -> F catches fast jumps across thin barriers
            // without falsely triggering when a gate closes behind Kid's heels!
            let prev = self.cd_last[x];
            let curr = self.cd_this[x];
            if (prev & 0x0F) == 0 && (curr & 0x0F) != 0 {
                collide_l = Some(x);
            }
            if (prev & 0xF0) == 0 && (curr & 0xF0) != 0 {
                collide_r = Some(x);
            }
        }

        (collide_l, collide_r)
    }

    fn init_cd_bufs(&mut self, by_this: i16) {
        let diff = by_this - self.block_y_last;
        if diff == 0 || diff == -3 || diff == 3 {
            self.sn_last = self.sn_this;
            self.cd_last = self.cd_this;
        } else if diff == -1 || diff == 2 {
            self.sn_last = self.sn_above;
            self.cd_last = self.cd_above;
        } else {
            self.sn_last = self.sn_below;
            self.cd_last = self.cd_below;
        }
        self.sn_this.fill(0xFF);
        self.sn_above.fill(0xFF);
        self.sn_below.fill(0xFF);
    }

    fn fill_cdata(&mut self, bp: &Blueprint, beg: i16, end: i16, by: i16, slot: i8) {
        if beg >= end {
            return;
        }
        for bx in beg..end {
            let hit = rdblock(bp, self.room, bx, by);
            // Gate clearance is checked later by handle_collisions and check_gate.
            let (left_bar, right_bar) = barrier_edges(hit.obj_id, bx).unwrap_or((255, 0));
            let lo = if left_bar < self.cd_right_ej {
                0x0F
            } else {
                0x00
            };
            let hi = if right_bar > self.cd_left_ej {
                0xF0
            } else {
                0x00
            };
            let idx = (hit.bx as usize).min(9);

            match slot {
                0 => {
                    self.cd_this[idx] = hi | lo;
                    self.sn_this[idx] = hit.room;
                    self.cd_columns[idx] = bx;
                }
                1 => {
                    self.cd_below[idx] = hi | lo;
                    self.sn_below[idx] = hit.room;
                }
                _ => {
                    self.cd_above[idx] = hi | lo;
                    self.sn_above[idx] = hit.room;
                }
            }
        }
    }

    fn collision_tile(&self, bp: &Blueprint, column: usize) -> BlockHit {
        // The sample already resolved the room. Reusing row -1 or 3 would cross twice.
        let row = self.block_y_last.rem_euclid(ROOM_ROWS as i16);
        rdblock(bp, self.sn_this[column], column as i16, row)
    }

    /// COLL.S BumpSound pairs the impact sound with an alert.
    fn bump_sound(&mut self, audio: &mut AudioQueue) {
        self.alert_guard_sound = true;
        audio.push(SoundId::BumpWall);
    }

    fn handle_collisions(
        &mut self,
        bp: &mut Blueprint,
        coll_l: Option<usize>,
        coll_r: Option<usize>,
        ch_tables: &[Option<&ImageTable>],
        audio: &mut AudioQueue,
    ) {
        if !self.alive
            || self.posn == 177
            || matches!(self.action, 2 | 6)
            || (135..149).contains(&self.posn)
        {
            return;
        }

        let (coll_x, hit_left_edge) = if let Some(cx) = coll_l {
            (cx, true)
        } else if let Some(cx) = coll_r {
            (cx, false)
        } else {
            return;
        };

        let facing_match = if hit_left_edge {
            matches!(self.face, Direction::Right)
        } else {
            matches!(self.face, Direction::Left)
        };
        if !facing_match && self.sword_drawn != 2 {
            return;
        }

        let hit = self.collision_tile(bp, coll_x);
        if hit.obj_id == GATE && self.is_gate_open(hit.spec) {
            return;
        }
        // COLL.S tests the raw state on entry. CHECKSLICE separately tests overlap.
        if hit.obj_id == SLICER && hit.spec != 2 {
            return;
        }
        // `COLL.S:537-560` (`:mirror`): running jump Right-to-Left (`posn 39..=43`) smashes & passes through mirror!
        if hit.obj_id == MIRROR
            && matches!(self.face, Direction::Left)
            && (39..=43).contains(&self.posn)
        {
            let loc = (hit.by * 10 + hit.bx) as usize;
            bp.set_spec(hit.room, loc, 86); // `SMASHMIRROR` (`MOVER.S:259`)
            self.smashed_mirror = true;
            audio.push(SoundId::MirrorCrack);
            return;
        }

        let bar_bx = self.cd_columns[coll_x];
        let Some((left_bar, right_bar)) = barrier_edges(hit.obj_id, bar_bx) else {
            return;
        };
        if hit_left_edge {
            self.x -= (self.cd_right_ej - left_bar + 1).max(0);
        } else {
            self.x += (right_bar - self.cd_left_ej + 1).max(0);
        }
        self.setup_char();
        self.reread_blocks();
        self.get_edges(ch_tables);

        // COLL.S:649–677 uses the side of the collision, which can differ
        // from the Kid's facing while backing into a wall with a sword.
        let check_bx = if hit_left_edge && hit.obj_id == BLOCK {
            bar_bx - 1
        } else if !hit_left_edge && matches!(hit.obj_id, BLOCK | PANELWIF | PANELWOF) {
            bar_bx + 1
        } else {
            bar_bx
        };
        let support = rdblock(bp, self.room, check_bx, self.block_y).obj_id;
        let fy = floor_y_for(self.block_y);

        if is_space(support) || (self.sword_drawn != 2 && fy - self.y >= 15) {
            self.x = add_dir_x(self.x, self.face, -4);
            if self.action == 4 {
                self.vel_x = 0;
            } else {
                self.jump_seq(SEQ_BUMPFALL);
                self.anim_char(audio);
            }
            self.bump_sound(audio);
        } else {
            self.y = fy;
            if self.vel_y >= OOF_VELOCITY {
                self.x = add_dir_x(self.x, self.face, -5);
                return;
            }
            self.vel_y = 0;
            // COLL.S:788–808 backs the fighter off the barrier silently.
            if self.sword_drawn == 2 && !facing_match {
                self.jump_seq(SEQ_BUMPENGBACK);
                self.anim_char(audio);
                self.x = add_dir_x(self.x, self.face, 1);
                return;
            }
            self.jump_seq(if self.sword_drawn == 2 {
                SEQ_BUMPENGFWD
            } else if matches!(self.posn, 24 | 25 | 40..=42 | 102..=106) {
                SEQ_HARDBUMP
            } else {
                SEQ_BUMP
            });
            self.anim_char(audio);
            self.bump_sound(audio);
        }
    }

    /// `CHECKGATE` (`COLL.S:1319-1368`): knocks standing/crouching/turning Kid ±5px clear when a gate
    /// lowers directly onto him instead of trapping him inside the bars.
    fn check_gate(
        &mut self,
        bp: &Blueprint,
        ch_tables: &[Option<&ImageTable>],
        audio: &mut AudioQueue,
    ) {
        if !self.alive {
            return;
        }
        if !(self.posn == 15 || (108..=110).contains(&self.posn) || self.action == 7) {
            return;
        }
        for x in 0..10 {
            let sn = self.sn_this[x];
            if sn == 0xFF || (self.cd_this[x] & self.cd_last[x]) != 0xFF {
                continue;
            }
            let hit = self.collision_tile(bp, x);
            if hit.obj_id == GATE && !self.is_gate_open(hit.spec) {
                let gate_edge = block_edge(self.cd_columns[x]) + ANGLE + 10;
                if self.x < gate_edge {
                    self.x -= 5;
                } else {
                    self.x += 5;
                }
                self.setup_char();
                self.reread_blocks();
                self.get_edges(ch_tables);
                self.bump_sound(audio);
                return;
            }
        }
    }

    // -----------------------------------------------------------------------
    // `CHECKFLOOR` + `CHECKPRESS` + `CHECKSPIKES` + `CHECKIMPALE` + `CHECKSLICE`
    // -----------------------------------------------------------------------
    fn check_floor(
        &mut self,
        bp: &mut Blueprint,
        level_num: u8,
        bridge_active: bool,
        mover: &mut MoverState,
        _ch_tables: &[Option<&ImageTable>],
        audio: &mut AudioQueue,
    ) {
        match self.action {
            6 | 2 => {}
            5 => {
                if self.posn == 109 || self.posn == 185 {
                    self.on_ground(bp, level_num, bridge_active, mover, audio);
                }
            }
            // The level 6 plunge bypasses the room below. Its floor cannot
            // catch the Kid while the vertical coordinate is wrapping.
            4 if level_num == 6 && self.room == 1 && self.y >= BOT_CUT_EDGE => {}
            4 => self.falling(bp, mover, audio),
            3 => {
                if (102..106).contains(&self.posn) {
                    self.fall_on(bp, audio);
                }
            }
            _ => self.on_ground(bp, level_num, bridge_active, mover, audio),
        }
    }

    fn falling(&mut self, bp: &mut Blueprint, mover: &mut MoverState, audio: &mut AudioQueue) {
        let fy = floor_y_for(self.block_y);
        if self.y < fy {
            self.fall_on(bp, audio);
            return;
        }

        let mut under = self.get_underft(bp);
        if under.obj_id == BLOCK {
            under = self.inside_block(bp);
        }
        if !is_space(under.obj_id) {
            self.hit_floor(bp, mover, audio);
        } else {
            self.block_y += 1;
        }
    }

    fn hit_floor(&mut self, bp: &mut Blueprint, mover: &mut MoverState, audio: &mut AudioQueue) {
        self.y = floor_y_for(self.block_y);

        let under = self.get_underft(bp);
        if under.obj_id == SPIKES && MoverState::get_spikes_status(under.spec) != 0 {
            self.do_impale(bp, under, mover, audio);
            return;
        }

        if is_space(self.get_infront(bp).obj_id) && self.dist_to_eob() < 4 {
            self.x = add_dir_x(self.x, self.face, -3);
            self.reread_blocks();
            let reunder = self.get_underft(bp);
            if reunder.obj_id == SPIKES && MoverState::get_spikes_status(reunder.spec) != 0 {
                self.do_impale(bp, reunder, mover, audio);
                return;
            }
        } else if self.alive && self.dist_to_eob() >= 12 {
            let beh = self.get_behind(bp);
            if beh.obj_id == SPIKES && MoverState::get_spikes_status(beh.spec) != 0 {
                self.do_impale(bp, beh, mover, audio);
                return;
            }
        }

        mover.trigger_slicers_on_row(bp, self.room, self.block_y);
        self.alert_guard_sound = true;

        let land_seq = if !self.alive || self.vel_y >= DEATH_VELOCITY {
            self.hp = 0;
            self.alive = false;
            self.inverted = false;
            self.flash_rgb = Some([210, 20, 20]);
            self.flash_ticks = 2;
            self.hit_star_ticks = 3;
            audio.push(SoundId::Splat);
            SEQ_HARDLAND
        } else if self.vel_y >= OOF_VELOCITY {
            self.hp = self.hp.saturating_sub(1);
            self.flash_rgb = Some([210, 20, 20]);
            self.flash_ticks = 2;
            self.hit_star_ticks = 3;
            audio.push(SoundId::HardLand);
            if self.hp == 0 {
                self.alive = false;
                self.inverted = false;
                SEQ_HARDLAND
            } else {
                SEQ_MEDLAND
            }
        } else {
            audio.push(SoundId::MediumLand);
            if self.sword_drawn == 2 {
                SEQ_LANDENGARDE
            } else {
                SEQ_SOFTLAND
            }
        };

        self.jump_seq(land_seq);
        self.anim_char(audio);
        self.vel_y = 0;
        self.vel_x = 0;
    }

    fn fall_on(&mut self, bp: &Blueprint, audio: &mut AudioQueue) {
        if !self.ctrl.btn || !self.alive || self.vel_y >= GRAB_SPEED {
            return;
        }
        let fy = floor_y_for(self.block_y);
        if self.y + GRAB_LEAD < fy {
            return;
        }

        let saved_x = self.x;
        self.x = add_dir_x(self.x, self.face, GRAB_REACH);
        self.reread_blocks();

        let above = self.get_above(bp);
        let above_inf = self.get_above_inf(bp);
        if !self.check_ledge(above.obj_id, above_inf) {
            self.x = saved_x;
            self.reread_blocks();
            return;
        }

        let d = self.dist_to_eob();
        self.x = add_dir_x(self.x, self.face, d);
        self.y = fy;
        self.vel_y = 0;
        self.vel_x = 0;
        self.jump_seq(SEQ_FALLHANG);
        self.anim_char(audio);
        self.stunned = STUN_TIME;
    }

    fn on_ground(
        &mut self,
        bp: &mut Blueprint,
        level_num: u8,
        bridge_active: bool,
        mover: &mut MoverState,
        audio: &mut AudioQueue,
    ) {
        if !self.frame.has_floor_check() {
            return;
        }
        let mut under = self.get_underft(bp);
        if under.obj_id == BLOCK {
            under = self.inside_block(bp);
        }
        if !is_space(under.obj_id) {
            return;
        }

        // `CTRL.S:326-352`: Level 12 invisible phantom bridge materializes after Shadow merge!
        if level_num == 12
            && bridge_active
            && self.block_y == 0
            && (self.room == 2 || (self.room == 13 && self.block_x >= 6))
            && (0..10).contains(&self.block_x)
        {
            bp.set_tile(self.room, self.block_x as usize, FLOOR, 0);
            return;
        }

        self.sword_drawn = 0;
        self.block_y += 1;
        mover.trigger_slicers_on_row(bp, self.room, self.block_y);
        self.rjump_flag = self.posn;

        let fall_seq = match self.posn {
            9 => SEQ_STEPFALL,
            13 => SEQ_STEPFALL2,
            26 => SEQ_JUMPFALL,
            44 => SEQ_RJUMPFALL,
            81..=85 => {
                self.x = add_dir_x(self.x, self.face, 5);
                self.reread_blocks();
                SEQ_STEPFALL2
            }
            150..=179 => {
                // CTRL.S:381–384, 418–421 sets droppedout only for a combat pose.
                self.dropped_out = true;
                SEQ_FIGHTFALL
            }
            _ => SEQ_STEPFALL,
        };

        self.jump_seq(fall_seq);
        self.anim_char(audio);
        self.reread_blocks();

        let u = self.get_underft(bp).obj_id;
        if is_wall(u, self.face) {
            self.inside_block(bp);
        } else if is_wall(self.get_infront(bp).obj_id, self.face) {
            if self.rjump_flag == 44 && self.dist_to_eob() < 6 {
                self.jump_seq(SEQ_PATCHFALL);
                self.anim_char(audio);
            } else {
                self.x = add_dir_x(self.x, self.face, -1);
            }
            self.reread_blocks();
        }
    }

    fn inside_block(&mut self, bp: &Blueprint) -> BlockHit {
        let d = self.dist_to_eob();
        let shift = if d < 8 && self.get_infront(bp).obj_id != BLOCK {
            d + 4
        } else if self.get_behind(bp).obj_id == BLOCK {
            -(d + 14) + 8
        } else {
            -d + 8
        };
        self.x = add_dir_x(self.x, self.face, shift);
        self.reread_blocks();
        self.get_underft(bp)
    }

    /// `CHECKPRESS` (`CTRL.S` lines 1939-2006).
    fn check_press(&mut self, bp: &mut Blueprint, mover: &mut MoverState, audio: &mut AudioQueue) {
        let is_hanging = (87..100).contains(&self.posn) || (135..141).contains(&self.posn);
        let hit = if is_hanging {
            self.get_above(bp)
        } else if self.posn == 79 {
            // Jumping up to touch ceiling -> breaks loose floor overhead!
            let above = self.get_above(bp);
            if above.obj_id == LOOSE {
                let loc = (above.by * 10 + above.bx) as u8;
                mover.break_loose(bp, above.room, loc, 1, audio);
            }
            return;
        } else if matches!(self.action, 0 | 1 | 5 | 7) && self.frame.has_floor_check() {
            self.get_underft(bp)
        } else {
            return;
        };

        self.alert_guard_sound |= mover.press_tile(bp, hit, self.alive, audio);
    }

    /// `CHECKSPIKES` (`CTRLSUBS.S` lines 1868-1905): triggers spikes beneath Kid.
    fn check_spikes(&self, bp: &mut Blueprint, mover: &mut MoverState, audio: &mut AudioQueue) {
        let lb = get_block_xp(self.left_ej);
        let rb = get_block_xp(self.right_ej);
        if rb < 0 {
            return;
        }
        for bx in lb..=rb {
            let mut by = self.block_y;
            for _ in 0..3 {
                let hit = rdblock(bp, self.room, bx, by);
                if hit.obj_id == SPIKES {
                    let loc = (hit.by * 10 + hit.bx) as u8;
                    mover.trig_spikes(bp, hit.room, loc, audio);
                    break;
                }
                if !is_space(hit.obj_id) {
                    break;
                }
                by += 1;
            }
        }
    }

    /// `CHECKIMPALE` & `DOIMPALE` (`CTRL.S` lines 2016-2087).
    fn check_impale(&mut self, bp: &mut Blueprint, mover: &mut MoverState, audio: &mut AudioQueue) {
        if !self.alive {
            return;
        }
        let hit = self.get_underft(bp);
        if hit.obj_id != SPIKES {
            return;
        }
        let status = MoverState::get_spikes_status(hit.spec);
        let lethal = match self.posn {
            7..=14 => status >= 2,
            26 | 43 => status != 0,
            _ => false,
        };
        if lethal {
            self.do_impale(bp, hit, mover, audio);
        }
    }

    fn do_impale(
        &mut self,
        bp: &mut Blueprint,
        hit: BlockHit,
        mover: &mut MoverState,
        audio: &mut AudioQueue,
    ) {
        let loc = (hit.by * 10 + hit.bx) as u8;
        mover.jam_spikes(bp, hit.room, loc);
        self.y = floor_y_for(self.block_y);
        self.x = add_dir_x(block_edge(hit.bx) + 10, self.face, 8);
        self.vel_y = 0;
        self.vel_x = 0;
        self.hp = 0;
        self.alive = false;
        self.inverted = false;
        self.sword_drawn = 0;
        self.flash_rgb = Some([210, 20, 20]);
        self.flash_ticks = 2;
        audio.push(SoundId::Impaled);
        self.jump_seq(SEQ_IMPALE);
        self.anim_char(audio);
    }

    /// `CHECKSLICE` (`COLL.S` lines 1186-1230): slices Kid if overlapping a closed slicer (`slicerExt = 2`).
    fn check_slice(&mut self, bp: &mut Blueprint, audio: &mut AudioQueue) {
        if !self.alive {
            return;
        }
        for x in 0..10 {
            if self.cd_this[x] != 0xFF {
                continue;
            }
            let hit = self.collision_tile(bp, x);
            if hit.obj_id == SLICER && usize::from(hit.spec & 0x7F) == 2 {
                // Mark slicer bloodied (`bit 7`) & halve Kid!
                let loc = (hit.by * 10 + hit.bx) as usize;
                bp.set_spec(hit.room, loc, hit.spec | 0x80);
                self.y = floor_y_for(self.block_y);
                self.x = add_dir_x(block_edge(self.cd_columns[x]) + 7, self.face, 8);
                self.hp = 0;
                self.alive = false;
                self.inverted = false;
                self.sword_drawn = 0;
                self.flash_rgb = Some([210, 20, 20]);
                self.flash_ticks = 2;
                audio.push(SoundId::Chomped);
                self.jump_seq(SEQ_HALVE);
                self.anim_char(audio);
                return;
            }
        }
    }

    // -----------------------------------------------------------------------
    // `CUTCHECK` / `cutchar` / `CUT` (`AUTO.S`) — returns `true` if room changed!
    // -----------------------------------------------------------------------
    pub(crate) fn cut_check(
        &mut self,
        bp: &mut Blueprint,
        level_num: u8,
        ch_tables: &[Option<&ImageTable>],
    ) -> bool {
        if self.room == 0 {
            return false;
        }
        // A hit or a Shadow merge can change the final pose and position.
        self.setup_char();
        self.reread_blocks();
        self.get_edges(ch_tables);
        if self.cut_timer > 0 {
            self.cut_timer -= 1;
            return false;
        }

        let dir: Option<u8> = if !matches!(self.action, 3..=5) && self.y < TOP_CUT_EDGE_PL {
            Some(2)
        } else if self.y >= BOT_CUT_EDGE {
            Some(3)
        } else if (135..150).contains(&self.posn)
            || (110..120).contains(&self.posn)
            || (150..163).contains(&self.posn)
            || (166..169).contains(&self.posn)
            || self.action == 7
        {
            None
        } else {
            match self.face {
                Direction::Left => {
                    if self.left_ej <= LEFT_CUT_EDGE {
                        Some(0)
                    } else if self.left_ej > SCRN_RIGHT {
                        Some(1)
                    } else {
                        None
                    }
                }
                Direction::Right => {
                    let right_tile = rdblock(bp, self.room, 9, self.block_y).obj_id;
                    let panel_blocks = right_tile == PANELWIF || right_tile == PANELWOF;
                    if !panel_blocks && self.right_ej >= RIGHT_CUT_EDGE {
                        Some(1)
                    } else if self.right_ej < SCRN_LEFT {
                        Some(0)
                    } else {
                        None
                    }
                }
            }
        };

        let Some(d) = dir else { return false };

        // AUTO.S CUTDOWN keeps the plunge in room 1 until the level changes.
        if d == 3 && level_num == 6 && self.room == 1 {
            return false;
        }

        // Level 3 milestone (`AUTO.S:1589-1600`): cutting left out of Room 7
        if level_num == 3 && self.room == 7 && d == 0 {
            self.level3_milestone_hit = true;
        }
        // Level 12 `stealsword` (`AUTO.S:1605-1618`): cutting right out of Room 18 removes Room 15 sword
        if level_num == 12 && self.room == 18 && d == 1 {
            bp.set_tile(15, 1, FLOOR, 0);
            self.level12_steal_sword_hit = true;
        }

        let next_room = adj_room(bp, self.room, d);
        if next_room == 0 {
            if d == 3 && self.y >= BOT_CUT_EDGE + 40 {
                self.alive = false;
                self.inverted = false;
                self.hp = 0;
            }
            return false;
        }

        self.room = next_room;
        self.cut_timer = 2; // `TOPCTRL.S:922-923`
        self.last_cut_dir = Some(d);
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
        self.get_edges(ch_tables);
        self.reset_cd_buffers();
        true
    }

    pub fn push_to_draw_lists(&self, bp: &Blueprint, eor_flicker: bool, lists: &mut DrawLists) {
        let (tab_idx, img_id) = self.frame.decode_image();
        if img_id == 0 {
            return;
        }

        let xco = self.fchar_x.div_euclid(7);
        let offset = self.fchar_x.rem_euclid(7) as u8;
        let mirror = matches!(self.face, Direction::Right);
        let clip = self.compute_crop_rect(bp);

        lists.mid.push(MidCmd {
            xco,
            offset,
            yco: self.fchar_y,
            image: img_id,
            table: MidTable::Char(tab_idx),
            op: if eor_flicker {
                HiresOp::Eor
            } else {
                HiresOp::Mask
            },
            mirror,
            kind: MidDrawKind::LayWithSave,
            clip,
        });

        // Draw Kid's sword when en garde or sheathing (`SETUPSWORD`)
        if self.sword_drawn != 0 || (229..238).contains(&self.posn) {
            push_sword_overlay(
                self.frame,
                self.fchar_x,
                self.fchar_y,
                self.face,
                clip,
                lists,
            );
        }

        // `SETUPCOMIX` (`GAMEBG.S:965-1038`): red impact star when Kid takes damage
        if self.hit_star_ticks > 0 {
            let sx = (self.fchar_x & !1).max(0); // even parity -> NTSC red/orange star
            lists.mid.push(MidCmd {
                xco: sx.div_euclid(7),
                offset: sx.rem_euclid(7) as u8,
                yco: (self.fchar_y - 18).max(20),
                image: 0x41, // `starimage` in `IMG.CHTAB1`
                table: MidTable::Char(0),
                op: HiresOp::Mask,
                mirror: false,
                kind: MidDrawKind::LayWithSave,
                clip: ClipRect::FULL_SCREEN,
            });
        }
    }

    /// `REFLECTION` (`MISC.S:486-558`): draws Kid's live reflection inside the Level 4 Mirror.
    pub fn push_mirror_reflection(&self, bp: &Blueprint, lists: &mut DrawLists) {
        if !self.alive || self.room != 4 || self.block_y != 0 || self.fchar_y <= BLOCK_TOP[1] {
            return;
        }
        let mir = rdblock(bp, 4, 4, 0);
        if mir.obj_id != MIRROR || mir.spec == 86 {
            return;
        }
        // Mirror sits at col 4 (`x_mir = block_edge(4) + ANGLE + 10` = 123); reflect when Kid is to the right!
        let mir_x = block_edge(4) + ANGLE + 10;
        let dmirr = self.x - mir_x;
        if !(0..=56).contains(&dmirr) {
            return;
        }
        let (tab_idx, img_id) = self.frame.decode_image();
        if img_id == 0 {
            return;
        }
        let refl_face = match self.face {
            Direction::Left => Direction::Right,
            Direction::Right => Direction::Left,
        };
        let refl_x = mir_x - dmirr;
        let x140 = add_dir_x(refl_x, refl_face, i16::from(self.frame.dx));
        let x280 = (x140 - SCRN_LEFT) * 2;
        let mirror_blit = matches!(refl_face, Direction::Right);
        let clip = ClipRect {
            left: crop::MIRROR_LEFT,
            right: 40,
            top: BLOCK_TOP[1],
            bottom: 192,
        };
        lists.mid.push(MidCmd {
            xco: x280.div_euclid(7),
            offset: x280.rem_euclid(7) as u8,
            yco: self.fchar_y,
            image: img_id,
            table: MidTable::Char(tab_idx),
            op: HiresOp::Mask,
            mirror: mirror_blit,
            kind: MidDrawKind::LayWithSave,
            clip,
        });
    }
}

#[cfg(test)]
mod control_tests;

#[cfg(test)]
mod collision_tests {
    use super::*;
    use crate::game::level::BLUEPRINT_SIZE;

    fn empty_level() -> Blueprint {
        Blueprint::from_bytes(&[0; BLUEPRINT_SIZE]).unwrap()
    }

    #[test]
    fn forward_press_near_a_wall_or_gate_steps_only_once() {
        for (obj, col, spec, expected) in [
            (BLOCK, 5, 0, SEQ_STEPFWD1 + 3),
            (GATE, 4, 0, SEQ_STEPFWD1 + 3),
            (GATE, 4, 160, SEQ_STARTRUN),
            (SLICER, 5, 2, SEQ_STARTRUN),
        ] {
            let mut bp = empty_level();
            bp.set_tile(1, col, obj, spec);
            let mut kid = KidState {
                x: block_edge(col as i16) + ANGLE + BAR_L[barrier_code(obj) as usize] - 4,
                ..KidState::default()
            };
            let right = InputState::from_bits(InputState::RIGHT);
            kid.ctrl.update_from_input(right);
            kid.do_start_run(&bp, &[]);
            assert_eq!(
                kid.seq_ptr,
                seq_entrypoint(expected).unwrap(),
                "object {obj}"
            );
            if expected != SEQ_STARTRUN {
                kid.jump_seq(SEQ_STAND);
                kid.ctrl.update_from_input(right);
                kid.do_start_run(&bp, &[]);
                assert_eq!(kid.seq_ptr, seq_entrypoint(SEQ_STAND).unwrap());
            }
        }
    }

    // Sample consecutive frames on either side of a barrier's leading edge.
    fn cross_edge(bp: &mut Blueprint, row: i16, col: i16, travel: i16) -> KidState {
        let edge = block_edge(col) + ANGLE;
        let mut kid = KidState {
            x: edge,
            block_y: row,
            y: floor_y_for(row),
            ..KidState::default()
        };
        kid.setup_char();
        kid.get_edges(&[]);
        kid.check_barr(bp);
        kid.x += travel;
        kid.setup_char();
        kid.get_edges(&[]);
        let (left, right) = kid.check_barr(bp);
        assert_eq!(left, Some(col.rem_euclid(ROOM_COLS as i16) as usize));
        kid.handle_collisions(bp, left, right, &[], &mut AudioQueue::new());
        kid.check_slice(bp, &mut AudioQueue::new());
        kid
    }

    #[test]
    fn wall_impacts_alert_on_the_ground_and_in_the_air() {
        for support in [FLOOR, SPACE] {
            let mut bp = empty_level();
            bp.set_tile(1, 3, support, 0);
            bp.set_tile(1, 4, BLOCK, 0);
            let kid = cross_edge(&mut bp, 0, 4, 2);
            assert!(kid.alert_guard_sound, "support {support}");
        }
    }

    #[test]
    fn only_the_forward_sword_bump_alerts() {
        let mut bp = empty_level();
        bp.set_tile(1, 3, FLOOR, 0);
        bp.set_tile(1, 4, BLOCK, 0);
        for face in [Direction::Right, Direction::Left] {
            let mut kid = KidState {
                x: block_edge(4) + ANGLE,
                face,
                sword_drawn: 2,
                ..KidState::default()
            };
            kid.sn_this[4] = 1;
            kid.cd_columns[4] = 4;
            let mut audio = AudioQueue::new();
            kid.handle_collisions(&mut bp, Some(4), None, &[], &mut audio);
            let forward = face == Direction::Right;
            assert_eq!(kid.alert_guard_sound, forward);
            assert_eq!(
                audio.drain_bytes().contains(&(SoundId::BumpWall as u8)),
                forward
            );
        }
    }

    #[test]
    fn hanging_on_loose_floor_alerts_but_hitting_the_ceiling_only_breaks_it() {
        for posn in [79, 87, 99, 135, 140] {
            let mut bp = empty_level();
            bp.set_tile(1, 0, LOOSE, 0);
            let mut kid = KidState {
                block_x: 0,
                block_y: 1,
                posn,
                ..KidState::default()
            };
            let mut audio = AudioQueue::new();
            kid.check_press(&mut bp, &mut MoverState::new(), &mut audio);
            assert_eq!(bp.tile(1, 0), Some((LOOSE, 1)));
            assert_eq!(audio.drain_bytes(), [SoundId::LooseFloorShake as u8]);
            assert_eq!(kid.alert_guard_sound, posn != 79);
        }
    }

    #[test]
    fn collision_reads_the_immediate_vertical_neighbor() {
        for (row, loc) in [(-1, 24), (3, 4)] {
            let mut bp = empty_level();
            bp.room_links[0].up = 2;
            bp.room_links[0].down = 2;
            bp.room_links[1].up = 3;
            bp.room_links[1].down = 3;
            bp.set_tile(2, loc, BLOCK, 0);
            let kid = cross_edge(&mut bp, row, 4, 2);
            assert!(kid.x < block_edge(4) + ANGLE, "row {row}");
        }
    }

    #[test]
    fn diagonal_collision_uses_the_visible_column() {
        let mut bp = empty_level();
        bp.room_links[0].right = 2;
        bp.room_links[0].down = 3;
        bp.room_links[1].down = 4;
        bp.room_links[2].right = 4;
        bp.set_tile(4, 0, BLOCK, 0);
        let kid = cross_edge(&mut bp, 3, 10, 2);
        assert!((SCRN_RIGHT..block_edge(10) + ANGLE).contains(&kid.x));
    }

    #[test]
    fn gate_closing_in_lower_left_room_pushes_toward_the_player_side() {
        let mut bp = empty_level();
        bp.room_links[0].left = 2;
        bp.room_links[1].down = 3;
        bp.set_tile(3, 9, GATE, 160);
        let x = block_edge(0) + ANGLE;
        let mut kid = KidState {
            x,
            block_y: 3,
            ..KidState::default()
        };
        kid.setup_char();
        kid.get_edges(&[]);
        kid.check_barr(&bp);
        bp.set_spec(3, 9, 0);
        kid.check_barr(&bp);
        kid.check_gate(&bp, &[], &mut AudioQueue::new());
        assert_eq!(kid.x, x + 5);
    }

    #[test]
    fn closed_slicer_blocks_a_fast_crossing_but_an_open_one_does_not() {
        let mut bp = empty_level();
        let edge = block_edge(4) + ANGLE;
        bp.set_tile(1, 4, SLICER, 1);
        assert_eq!(cross_edge(&mut bp, 0, 4, 12).x, edge + 12);
        bp.set_spec(1, 4, 2);
        let kid = cross_edge(&mut bp, 0, 4, 12);
        assert!(kid.alive && kid.x < edge);
    }

    #[test]
    fn slicer_closing_over_kid_in_an_adjacent_room_remains_lethal() {
        let mut bp = empty_level();
        bp.room_links[0].down = 2;
        bp.set_tile(2, 4, SLICER, 1);
        let mut kid = KidState {
            x: block_edge(4) + ANGLE + 2,
            block_y: 3,
            ..KidState::default()
        };
        kid.setup_char();
        kid.get_edges(&[]);
        kid.check_barr(&bp);
        bp.set_spec(2, 4, 2);
        assert_eq!(kid.check_barr(&bp), (None, None));
        kid.check_slice(&mut bp, &mut AudioQueue::new());
        assert!(!kid.alive);
        assert_eq!(bp.tile(2, 4), Some((SLICER, 0x82)));
    }
}
