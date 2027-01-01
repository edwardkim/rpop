//! Full-screen room renderer faithfully ported from `FRAMEADV.S` (`SURE`, `RedBlockSure`,
//! `RedDSure`, `drawc`, `drawb`, `drawd`, `drawa`, `drawfrnt`, gates, exits, spikes,
//! slicers, torches, bubbling flasks, loose floors) and `CTRLSUBS.S` (`GETSCRNS`).

use super::bgdata::*;
use super::lists::DrawLists;
use crate::game::level::{Blueprint, NUM_ROOMS, ROOM_COLS, ROOM_ROWS, TILES_PER_ROOM};
use crate::physics::KidState;
use crate::video::HiresOp;

/// The 8 neighboring rooms surrounding `scrn_num` (`GETSCRNS` in `CTRLSUBS.S`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct AdjacentRooms {
    pub left: u8,
    pub right: u8,
    pub above: u8,
    pub below: u8,
    pub below_left: u8,
    pub below_right: u8,
    pub above_left: u8,
    pub above_right: u8,
}

impl AdjacentRooms {
    pub fn for_room(bp: &Blueprint, room: u8) -> Self {
        let left = get_link(bp, room, |l| l.left);
        let right = get_link(bp, room, |l| l.right);
        let above = get_link(bp, room, |l| l.up);
        let below = get_link(bp, room, |l| l.down);

        Self {
            left,
            right,
            above,
            below,
            below_left: get_link(bp, below, |l| l.left),
            below_right: get_link(bp, below, |l| l.right),
            above_left: get_link(bp, above, |l| l.left),
            above_right: get_link(bp, above, |l| l.right),
        }
    }
}

fn get_link(bp: &Blueprint, room: u8, f: impl FnOnce(crate::game::level::RoomLinks) -> u8) -> u8 {
    if room == 0 || usize::from(room) > NUM_ROOMS {
        0
    } else {
        f(bp.room_links[usize::from(room) - 1])
    }
}

/// FRAMEADV.S:1643–1659. CROPCHAR uses the first scanline of the moving door.
pub(crate) fn exit_door_top(dy: i16, spec: u8) -> Option<i16> {
    let ay = dy - 3;
    (dy >= 67).then_some(ay - 14 - i16::from(spec >> 2))
}

/// Runtime context mirroring `FRAMEADV.S` zero-page variables during `SURE`.
struct RoomBuilder<'a> {
    bp: &'a Blueprint,
    level_num: u8,
    is_palace: bool,
    scrn_num: u8,
    adj: AdjacentRooms,
    lists: &'a mut DrawLists,
    anim_tick: u64,
    kid: Option<&'a KidState>,

    // Loop locals from `FRAMEADV.S`
    rowno: usize,
    colno: usize,
    ay: i16,
    dy: i16,
    blockxco: u8,
    objid: u8,
    state: u8,
    preced: u8,
    spreced: u8,
    prev: [u8; 3],
    sprev: [u8; 3],
    below: [u8; ROOM_COLS],
    sbelow: [u8; ROOM_COLS],
}

/// Builds the complete `DrawLists` for `room` (1-based `1..=24`) using `FRAMEADV.S` `SURE`.
pub fn build_room_sure(
    bp: &Blueprint,
    level_num: u8,
    room: u8,
    is_palace: bool,
    anim_tick: u64,
    lists: &mut DrawLists,
) {
    build_room(bp, level_num, room, is_palace, anim_tick, None, lists);
}

pub(crate) fn build_room(
    bp: &Blueprint,
    level_num: u8,
    room: u8,
    is_palace: bool,
    anim_tick: u64,
    kid: Option<&KidState>,
    lists: &mut DrawLists,
) {
    lists.clear();
    lists.gen_cls = true;

    let adj = AdjacentRooms::for_room(bp, room);
    let mut b = RoomBuilder {
        bp,
        level_num,
        is_palace,
        scrn_num: room,
        adj,
        lists,
        anim_tick,
        kid,
        rowno: 0,
        colno: 0,
        ay: 0,
        dy: 0,
        blockxco: 0,
        objid: 0,
        state: 0,
        preced: 0,
        spreced: 0,
        prev: [0; 3],
        sprev: [0; 3],
        below: [0; ROOM_COLS],
        sbelow: [0; ROOM_COLS],
    };

    b.sure();
}

impl<'a> RoomBuilder<'a> {
    fn sure(&mut self) {
        self.get_prev();

        // Draw 3 rows of 10 blocks bottom-to-top (`ldy #2` down to `0`), left-to-right.
        for row in (0..ROOM_ROWS).rev() {
            self.rowno = row;
            self.dy = i16::from(ROW_DY[row]);
            self.ay = self.dy - 3;

            self.preced = self.prev[row];
            self.spreced = self.sprev[row];
            self.get_below(self.scrn_num, self.adj.below, self.adj.below_left);

            for col in 0..ROOM_COLS {
                self.colno = col;
                self.blockxco = (col * 4) as u8;

                let tile_idx = row * ROOM_COLS + col;
                let (obj, st) = self.get_obj_id(self.scrn_num, tile_idx);
                self.objid = obj;
                self.state = st;

                self.red_block_sure();

                self.preced = self.objid;
                self.spreced = self.state;
            }
        }

        // Now draw bottom row of screen above (D-sections only, `Dy = 2`, `Ay = -1`).
        self.rowno = 2;
        self.dy = 2;
        self.ay = -1;
        self.preced = SPACE;
        self.spreced = 0;

        // Pretend we're on screen above (`scrnBelow = SCRNUM`, `scrnBelowL = scrnLeft`)
        self.get_below(self.adj.above, self.scrn_num, self.adj.left);

        for col in 0..ROOM_COLS {
            self.colno = col;
            self.blockxco = (col * 4) as u8;

            let tile_idx = 20 + col;
            if self.adj.above == 0 {
                self.objid = FLOOR;
                self.state = 0;
            } else {
                let (obj, st) = self.get_obj_id_direct(self.adj.above, tile_idx);
                self.objid = obj;
                self.state = st;
            }

            self.red_d_sure();

            self.preced = self.objid;
            self.spreced = self.state;
        }
    }

    /// `getobjid` (`FRAMEADV.S` lines 2041-2109).
    fn get_obj_id(&self, room: u8, tile_idx: usize) -> (u8, u8) {
        if room == 0 {
            return (SPACE, 0);
        }
        self.get_obj_id_direct(room, tile_idx)
    }

    /// `getobjid1` (`FRAMEADV.S` lines 2047-2099).
    fn get_obj_id_direct(&self, room: u8, tile_idx: usize) -> (u8, u8) {
        let Some((raw_id, raw_spec)) = self.bp.tile(room, tile_idx) else {
            return (SPACE, 0);
        };
        let mut obj = raw_id;
        let mut st = raw_spec;

        if obj == PRESSPLATE {
            let link_val = self.bp.link_map[usize::from(st)] & 0x1F;
            if link_val >= 2 {
                obj = DPRESSPLATE;
            }
        } else if obj == UPRESSPLATE {
            let link_val = self.bp.link_map[usize::from(st)] & 0x1F;
            if link_val >= 2 {
                obj = FLOOR;
                st = 0;
            }
        } else if obj == TORCH && self.kid.is_none() {
            // The room explorer has no simulation. Gameplay reads the stored phase.
            let phase = ((self.anim_tick as usize) + tile_idx * 5 + usize::from(room) * 3)
                % TORCH_FLAME.len();
            st = phase as u8;
        } else if obj == FLASK && self.kid.is_none() {
            let pot_type = st & 0xE0;
            if pot_type != EMPTY_POT {
                // `MOVER.S:1111-1117`: active potions cycle frames 1..=8 (never 0 = empty flask!)
                let phase = 1
                    + (((self.anim_tick as usize) + tile_idx * 3 + usize::from(room))
                        % (BUBBLE_FRAMES.len() - 1));
                st = pot_type | (phase as u8);
            }
        } else if obj == SWORD && self.kid.is_none() {
            // `MOVER.S:1042-1056`: periodic sword gleam flash
            st = u8::from((self.anim_tick + tile_idx as u64 * 7).is_multiple_of(48));
        }

        (obj, st)
    }

    /// `getprev` (`FRAMEADV.S` lines 561-602).
    fn get_prev(&mut self) {
        if self.adj.left == 0 {
            self.prev = [BLOCK; 3];
            self.sprev = [0; 3];
        } else {
            for (r, &tile_idx) in [9usize, 19, 29].iter().enumerate() {
                let (obj, st) = self.get_obj_id_direct(self.adj.left, tile_idx);
                self.prev[r] = obj;
                self.sprev[r] = st;
            }
        }
    }

    /// `getbelow` (`FRAMEADV.S` lines 616-700).
    fn get_below(&mut self, cur_scrn: u8, scrn_below: u8, scrn_below_l: u8) {
        if self.rowno < 2 {
            // Looking below top or middle row (onscreen)
            self.below[0] = self.prev[self.rowno + 1];
            self.sbelow[0] = self.sprev[self.rowno + 1];
            let next_row_base = (self.rowno + 1) * ROOM_COLS;
            for x in 1..ROOM_COLS {
                let (obj, st) = self.get_obj_id(cur_scrn, next_row_base + (x - 1));
                self.below[x] = obj;
                self.sbelow[x] = st;
            }
        } else {
            // Looking below bottom row
            if scrn_below == 0 {
                for x in 1..ROOM_COLS {
                    self.below[x] = FLOOR;
                    self.sbelow[x] = 0;
                }
            } else {
                for y in 0..9 {
                    let (obj, st) = self.get_obj_id_direct(scrn_below, y);
                    self.below[y + 1] = obj;
                    self.sbelow[y + 1] = st;
                }
            }

            if scrn_below_l == 0 {
                self.below[0] = if self.level_num == 12 { SPACE } else { BLOCK };
                self.sbelow[0] = 0;
            } else {
                let (obj, st) = self.get_obj_id_direct(scrn_below_l, 9);
                self.below[0] = obj;
                self.sbelow[0] = st;
            }
        }
    }

    fn red_block_sure(&mut self) {
        self.draw_c();
        self.draw_mc();
        self.draw_b();
        self.draw_mb();
        self.draw_d();
        self.draw_md();
        self.draw_a();
        self.draw_ma();
        self.draw_frnt();
    }

    fn red_d_sure(&mut self) {
        self.draw_c();
        self.draw_mc();
        self.draw_b();
        self.draw_d();
        self.draw_md();
        self.draw_frnt();
    }

    fn add_back_checked(&mut self, xco: u8, yco: i16, img: u8, op: HiresOp) {
        if (0..192).contains(&yco) && (img & 0x7F) != 0 {
            self.lists.add_back(xco, yco as u8, img, op);
        }
    }

    fn add_fore_checked(&mut self, xco: u8, yco: i16, img: u8, op: HiresOp) {
        if (0..192).contains(&yco) && (img & 0x7F) != 0 {
            self.lists.add_fore(xco, yco as u8, img, op);
        }
    }

    fn madd_fore(&mut self, xco: u8, yco: i16, img: u8) {
        self.add_fore_checked(xco, yco, img, HiresOp::Mask);
        self.add_fore_checked(xco, yco, img, HiresOp::Ora);
    }

    fn check_c(&self) -> bool {
        self.objid == SPACE
            || self.objid == PILLARTOP
            || self.objid == PANELWOF
            || self.objid >= ARCHTOP1
    }

    fn draw_c(&mut self) {
        if !self.check_c() {
            return;
        }
        self.do_draw_c();
        self.do_mask_b();
    }

    fn do_draw_c(&mut self) {
        let below_obj = self.below[self.colno];
        let img = if below_obj == BLOCK {
            let idx = usize::from(self.sbelow[self.colno]);
            BLOCKC[if idx < BLOCKC.len() { idx } else { 0 }]
        } else {
            let idx = usize::from(below_obj);
            if idx >= NUM_TILE_TYPES {
                return;
            }
            let c = PIECEC[idx];
            if c == 0 {
                return;
            }
            if c == PANELC0 {
                let p_idx = usize::from(self.sbelow[self.colno]);
                if p_idx >= PANELC.len() {
                    return;
                }
                PANELC[p_idx]
            } else {
                c
            }
        };
        self.add_back_checked(self.blockxco, self.dy, img, HiresOp::Ora);
    }

    fn do_mask_b(&mut self) {
        let idx = usize::from(self.preced);
        if idx >= NUM_TILE_TYPES {
            return;
        }
        let m = MASKB[idx];
        if m != 0 {
            self.add_back_checked(self.blockxco, self.dy, m, HiresOp::And);
        }
    }

    fn draw_mc(&mut self) {
        if self.objid != SPACE && self.objid != PANELWOF && self.objid != PILLARTOP {
            return;
        }
        if self.below[self.colno] != GATE {
            return;
        }
        self.draw_gate_c();
    }

    fn draw_gate_c(&mut self) {
        self.add_back_checked(self.blockxco, self.dy, GATE_CMASK, HiresOp::And);
        let st = self.sbelow[self.colno].min(GMAXVAL);
        let gateposn = st >> 2;
        let idx = usize::from(gateposn & 7);
        self.add_back_checked(self.blockxco, self.dy, GATE8C[idx], HiresOp::Ora);
    }

    fn draw_b(&mut self) {
        if self.objid == BLOCK {
            return;
        }
        let p = self.preced;
        let p_idx = usize::from(p);
        if p_idx >= NUM_TILE_TYPES {
            return;
        }

        match p {
            SPACE => {
                let s = usize::from(self.spreced);
                if s < SPACEB.len() && SPACEB[s] != 0 {
                    let y = self.ay + i16::from(SPACEBY[s]);
                    self.add_back_checked(self.blockxco, y, SPACEB[s], HiresOp::Ora);
                }
                return;
            }
            FLOOR => {
                let s = usize::from(self.spreced);
                let s = if s < FLOORB.len() { s } else { 0 };
                if FLOORB[s] != 0 {
                    let y = self.ay + i16::from(FLOORBY[s]);
                    self.add_back_checked(self.blockxco, y, FLOORB[s], HiresOp::Ora);
                }
                return;
            }
            BLOCK => {
                let s = usize::from(self.spreced);
                let img = BLOCKB[if s < BLOCKB.len() { s } else { 0 }];
                let y = self.ay + i16::from(PIECEBY[p_idx]);
                self.add_back_checked(self.blockxco, y, img, HiresOp::Ora);
                return;
            }
            _ => {
                let mut img = PIECEB[p_idx];
                if img == PANELB0 {
                    let s = usize::from(self.spreced);
                    if s >= PANELB.len() {
                        return;
                    }
                    img = PANELB[s];
                    let y = self.ay + i16::from(PIECEBY[p_idx]);
                    self.add_back_checked(self.blockxco, y, img, HiresOp::Ora);
                    return;
                }
                if img != 0 {
                    let y = self.ay + i16::from(PIECEBY[p_idx]);
                    self.add_back_checked(self.blockxco, y, img, HiresOp::Ora);
                }
            }
        }

        // Palace wall stripe (`:stripe` in `FRAMEADV.S` lines 1020-1037)
        if self.is_palace {
            let stripe = BSTRIPE[p_idx];
            if stripe != 0 {
                self.add_back_checked(self.blockxco, self.ay - 32, stripe, HiresOp::Ora);
            }
        }
    }

    fn draw_mb(&mut self) {
        match self.preced {
            GATE => self.draw_gate_b(),
            SPIKES => self.draw_spike_b(),
            LOOSE => self.draw_loose_b(),
            TORCH => self.draw_torch_b(),
            EXIT => self.draw_exit_b(),
            _ => {}
        }
    }

    fn draw_d(&mut self) {
        let idx = usize::from(self.objid);
        if idx >= NUM_TILE_TYPES {
            return;
        }
        let op = if self.objid == PANELWOF {
            HiresOp::Ora
        } else {
            HiresOp::Sta
        };
        let img = if self.objid == BLOCK {
            let s = usize::from(self.state);
            BLOCKD[if s < BLOCKD.len() { s } else { 0 }]
        } else {
            PIECED[idx]
        };
        if img != 0 {
            self.add_back_checked(self.blockxco, self.dy, img, op);
        }
    }

    fn draw_md(&mut self) {
        if self.objid == LOOSE {
            let y = get_loose_index(self.state);
            let img = LOOSED[y];
            if img != 0 {
                self.add_back_checked(self.blockxco, self.dy, img, HiresOp::Sta);
            }
        }
    }

    fn draw_a(&mut self) {
        if self.preced == ARCHTOP1 && self.objid == PANELWOF {
            let idx = usize::from(self.objid);
            let y = self.ay + i16::from(PIECEAY[idx]);
            self.add_back_checked(self.blockxco, y, ARCHPANEL, HiresOp::Ora);
            return;
        }

        if matches!(self.preced, PANELWIF | PANELWOF | PILLARTOP | BLOCK) {
            let idx = usize::from(self.objid);
            if idx < NUM_TILE_TYPES && MASKA[idx] != 0 {
                self.add_back_checked(self.blockxco, self.ay, MASKA[idx], HiresOp::And);
            }
        }

        let idx = usize::from(self.objid);
        if idx >= NUM_TILE_TYPES {
            return;
        }
        let img = if self.objid == LOOSE {
            LOOSEA[get_loose_index(self.state)]
        } else {
            PIECEA[idx]
        };
        if img != 0 {
            let y = self.ay + i16::from(PIECEAY[idx]);
            self.add_back_checked(self.blockxco, y, img, HiresOp::Ora);
        }
    }

    fn draw_ma(&mut self) {
        match self.objid {
            SPIKES => self.draw_spike_a(),
            SLICER => self.draw_slicer_a(),
            FLASK => self.draw_flask_a(),
            SWORD => self.draw_sword_a(),
            _ => {}
        }
    }

    fn draw_frnt(&mut self) {
        // DrawGateBF? (FRAMEADV.S:829–842) overlays bars only for the Kid in the
        // preceding cell. At column zero that cell is in the room to the left.
        if self.preced == GATE
            && let Some(kid) = self.kid
            && kid.block_y == self.rowno as i16
            && kid.block_x == self.colno as i16 - 1
            && kid.room != self.adj.right
        {
            self.draw_gate_bf();
        }

        if self.objid == SLICER {
            self.draw_slicer_f();
            return;
        }

        let idx = usize::from(self.objid);
        if idx >= NUM_TILE_TYPES {
            return;
        }

        let mut img = FRONTI[idx];
        if self.objid == FLASK {
            let pot_bits = self.state & 0xE0;
            if pot_bits != 0xA0 && pot_bits >= 0x40 {
                img = SPECIALFLASK;
            }
        }
        if img == 0 {
            return;
        }

        let yco = self.ay + i16::from(FRONTY[idx]);
        let xco = self.blockxco.wrapping_add(FRONTX[idx]);

        // FRAMEADV.S:790–823 stores byte-aligned arches and dungeon posts directly.
        if self.objid >= ARCHTOP2 || (!self.is_palace && self.objid == POSTS) {
            self.add_fore_checked(xco, yco, img, HiresOp::Sta);
        } else if self.objid == BLOCK {
            let s = usize::from(self.state);
            let b_img = BLOCKFR[if s < BLOCKFR.len() { s } else { 0 }];
            self.add_fore_checked(xco, yco, b_img, HiresOp::Sta);
        } else {
            self.madd_fore(xco, yco, img);
        }
    }

    fn draw_loose_b(&mut self) {
        let idx = get_loose_index(self.spreced);
        let y = self.ay + i16::from(LOOSEBY[idx]);
        self.add_back_checked(self.blockxco, y, LOOSEB, HiresOp::Ora);
    }

    fn draw_spike_a(&mut self) {
        let idx = if (self.state & 0x80) != 0 {
            SPIKE_EXT
        } else {
            usize::from(self.state).min(SPIKEA.len() - 1)
        };
        let img = SPIKEA[idx];
        if img != 0 {
            self.add_back_checked(self.blockxco, self.ay - 1, img, HiresOp::Ora);
        }
    }

    fn draw_spike_b(&mut self) {
        let idx = if (self.spreced & 0x80) != 0 {
            SPIKE_EXT
        } else {
            usize::from(self.spreced).min(SPIKEB.len() - 1)
        };
        let img = SPIKEB[idx];
        if img != 0 {
            self.add_back_checked(self.blockxco, self.ay - 1, img, HiresOp::Ora);
        }
    }

    fn draw_torch_b(&mut self) {
        if self.blockxco == 0 {
            return; // no flame on leftmost torch (`FRAMEADV.S` line 1500)
        }
        let idx = usize::from(self.spreced);
        if idx >= TORCH_FLAME.len() {
            return;
        }
        let img = TORCH_FLAME[idx];
        self.add_back_checked(self.blockxco + 1, self.ay - 43, img, HiresOp::Sta);
    }

    fn draw_flask_a(&mut self) {
        let pot_type = self.state & 0xE0;
        let mut offset = BUBBLE_BASE_OFFSET;
        let mut yco = self.ay;

        let bubble_idx = if pot_type == EMPTY_POT {
            0
        } else {
            if pot_type == BOOST_POT {
                yco -= 4;
            } else if pot_type > BOOST_POT {
                offset += 1; // mystery potion (blue)
                yco -= 4;
            }
            let frame = usize::from(self.state & 0x1F);
            if frame < BUBBLE_FRAMES.len() {
                frame
            } else {
                0
            }
        };

        let img = BUBBLE_FRAMES[bubble_idx];
        let xco = i16::from(self.blockxco) + 2;
        yco -= 14;
        let start = self.lists.mid.len();
        self.lists
            .add_mid_bg_lay(xco, offset, yco, img, HiresOp::Sta);
        if self.lists.mid.len() != start {
            self.lists
                .objects
                .bubble(start, self.rowno * ROOM_COLS + self.colno);
        }
    }

    fn draw_sword_a(&mut self) {
        let img = if self.state == 1 {
            SWORDGLEAM1
        } else {
            SWORDGLEAM0
        };
        self.add_back_checked(self.blockxco, self.ay, img, HiresOp::Sta);
    }

    fn draw_slicer_a(&mut self) {
        let raw = usize::from(self.state & 0x7F).min(SLICER_RET);
        let seq = usize::from(SLICERSEQ[raw]).saturating_sub(1);
        let smeared = (self.state & 0x80) != 0;

        let bot = if smeared {
            SLICERBOT2[seq]
        } else {
            SLICERBOT[seq]
        };
        if bot != 0 {
            self.add_back_checked(self.blockxco, self.ay, bot, HiresOp::Ora);
        }
        let top = SLICERTOP[seq];
        if top != 0 {
            let y = self.ay - i16::from(SLICERGAP[seq]);
            self.add_back_checked(self.blockxco, y, top, HiresOp::Ora);
        }
    }

    fn draw_slicer_f(&mut self) {
        let raw = usize::from(self.state & 0x7F).min(SLICER_RET);
        let seq = usize::from(SLICERSEQ[raw]).saturating_sub(1);
        let img = SLICERFRNT[seq];
        if img != 0 {
            self.madd_fore(self.blockxco, self.ay, img);
        }
    }

    fn draw_exit_b(&mut self) {
        if self.blockxco >= 36 {
            return;
        }
        let xco = self.blockxco + 1;
        if self.scrn_num != self.bp.kid_start_scrn {
            self.add_back_checked(xco, self.ay - 12, STAIRS, HiresOp::Sta);
        }

        let Some(mut yco) = exit_door_top(self.dy, self.spreced) else {
            return;
        };
        let blockthr = self.dy - 67;
        while yco >= blockthr {
            self.add_back_checked(xco, yco, DOORMASK, HiresOp::And);
            self.add_back_checked(xco, yco, DOOR, HiresOp::Ora);
            yco -= 4;
        }

        let repair_y = self.ay - 64;
        if repair_y >= 0 {
            self.add_back_checked(xco, repair_y, TOPREPAIR, HiresOp::Sta);
        }
    }

    /// Both gate passes use setupdgb (FRAMEADV.S:1742–1762).
    fn gate_bounds(&self) -> (i16, i16) {
        let gateposn = i16::from(self.spreced.min(GMAXVAL) >> 2) + 1;
        (self.dy - 62, self.ay - gateposn)
    }

    fn draw_gate_b(&mut self) {
        let (blockthr, gatebot) = self.gate_bounds();

        if gatebot + 12 >= self.ay {
            // Bottom piece overlaps floor line -> restore bg + OR gate bottom
            let g_idx = usize::from(GATE);
            let y = self.ay + i16::from(PIECEBY[g_idx]);
            self.add_back_checked(self.blockxco, y, PIECEB[g_idx], HiresOp::Sta);
            if self.check_c() {
                self.do_draw_c();
            }
            self.draw_a();
            self.add_back_checked(self.blockxco, gatebot - 2, GATEBOT_ORA, HiresOp::Ora);
        } else {
            self.add_back_checked(self.blockxco, gatebot, GATEBOT_STA, HiresOp::Sta);
        }

        let mut yco = gatebot - 12;
        while (0..192).contains(&yco) {
            if yco - 7 < blockthr {
                break;
            }
            self.add_back_checked(self.blockxco, yco, GATE_B1, HiresOp::Sta);
            yco -= 8;
        }

        let rem_h = yco - blockthr + 1;
        if (1..=8).contains(&rem_h) {
            let img = GATE8B[(rem_h - 1) as usize];
            self.add_back_checked(self.blockxco, yco, img, HiresOp::Sta);
        }
    }

    /// `drawgatebf` (`FRAMEADV.S:1765-1811`): foreground pass of gate bars (`ORA`) over characters.
    fn draw_gate_bf(&mut self) {
        let (blockthr, gatebot) = self.gate_bounds();
        self.add_fore_checked(self.blockxco, gatebot - 2, GATEBOT_ORA, HiresOp::Ora);

        let mut yco = gatebot - 12;
        while (0..192).contains(&yco) {
            if yco - 7 < blockthr {
                break;
            }
            self.add_fore_checked(self.blockxco, yco, GATE_B1, HiresOp::Ora);
            yco -= 8;
        }
    }
}

/// `getloosey` (`FRAMEADV.S` lines 1433-1448).
#[inline]
fn get_loose_index(state: u8) -> usize {
    if (state & 0x80) == 0 {
        usize::from(state).min(LOOSEA.len() - 1)
    } else {
        let low = state & 0x7F;
        if low <= FFALLING { usize::from(low) } else { 1 }
    }
}

/// Initializes a freshly loaded `Blueprint`'s `blue_spec` gadget states,
/// faithfully matching `SUBS.S` `DoScrn` + `FRAMEADV.S` `GETINITOBJ`.
pub fn init_blueprint_objects(bp: &mut Blueprint) {
    const INIT_SETTINGS: [u8; 2] = [GMAXVAL, GMINVAL];

    for idx in 0..(NUM_ROOMS * TILES_PER_ROOM) {
        let obj = bp.blue_type[idx] & 0x1F;
        match obj {
            GATE => {
                let raw = bp.blue_spec[idx];
                bp.blue_spec[idx] = if raw >= 1 && usize::from(raw) <= INIT_SETTINGS.len() {
                    INIT_SETTINGS[usize::from(raw) - 1]
                } else {
                    GMINVAL
                };
            }
            LOOSE => {
                bp.blue_spec[idx] = 0;
            }
            FLASK => {
                bp.blue_spec[idx] = bp.blue_spec[idx].wrapping_shl(5);
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::level::BLUEPRINT_SIZE;

    #[test]
    fn explorer_draws_gate_bars_only_in_the_background() {
        let mut bp = Blueprint::from_bytes(&[0; BLUEPRINT_SIZE]).unwrap();
        bp.set_tile(1, 13, GATE, 0);
        let mut lists = DrawLists::new();
        build_room_sure(&bp, 1, 1, false, 0, &mut lists);
        assert!(lists.back.iter().any(|cmd| cmd.coded_img == GATE_B1));
        assert!(
            lists
                .fore
                .iter()
                .all(|cmd| !matches!(cmd.coded_img, GATE_B1 | GATEBOT_ORA))
        );
    }

    #[test]
    fn gate_overlay_tracks_the_kids_cell_and_excludes_the_room_to_the_right() {
        let mut bp = Blueprint::from_bytes(&[0; BLUEPRINT_SIZE]).unwrap();
        bp.room_links[0].right = 2;
        bp.room_links[0].left = 3;
        bp.set_tile(1, 13, GATE, 0);
        bp.set_tile(3, 19, GATE, 0);
        let mut kid = KidState::default();
        let mut lists = DrawLists::new();
        for (room, x, y, expected) in [
            (1, 3, 1, Some(16)),
            (1, 4, 1, None),
            (1, 3, 2, None),
            (2, 3, 1, None),
            (1, -1, 1, Some(0)),
        ] {
            kid.room = room;
            kid.block_x = x;
            kid.block_y = y;
            build_room(&bp, 1, 1, false, 0, Some(&kid), &mut lists);
            let bars: Vec<_> = lists
                .fore
                .iter()
                .filter(|cmd| cmd.coded_img == GATEBOT_ORA)
                .map(|cmd| cmd.xco)
                .collect();
            assert_eq!(bars, expected.as_slice(), "room {room}, block ({x}, {y})");
        }
    }

    #[test]
    fn gate_overlay_uses_the_background_height_and_skips_the_partial_top() {
        let mut bp = Blueprint::from_bytes(&[0; BLUEPRINT_SIZE]).unwrap();
        let kid = KidState::default();
        let mut lists = DrawLists::new();
        for (spec, ys) in [
            (0, &[59, 49, 41, 33, 25, 17][..]),
            (4, &[58, 48, 40, 32, 24, 16][..]),
            (GMAXVAL, &[12][..]),
            (255, &[12][..]),
        ] {
            bp.set_tile(1, 0, GATE, spec);
            build_room(&bp, 1, 1, false, 0, Some(&kid), &mut lists);
            let bars: Vec<_> = lists
                .fore
                .iter()
                .filter(|cmd| matches!(cmd.coded_img, GATEBOT_ORA | GATE_B1))
                .collect();
            assert_eq!(bars.len(), ys.len(), "spec {spec}");
            for (i, (cmd, &y)) in bars.iter().zip(ys).enumerate() {
                let image = if i == 0 { GATEBOT_ORA } else { GATE_B1 };
                assert_eq!((cmd.coded_img, cmd.yco, cmd.op), (image, y, HiresOp::Ora));
            }
        }
    }

    #[test]
    fn foreground_masks_palace_posts_but_stores_dungeon_posts_and_arches_directly() {
        use HiresOp::{Mask, Ora, Sta};

        let mut bp = Blueprint::from_bytes(&[0; BLUEPRINT_SIZE]).unwrap();
        bp.set_tile(1, 3, POSTS, 0);
        bp.set_tile(1, 4, ARCHTOP2, 0);
        let mut lists = DrawLists::new();
        for (level, expected) in [(1, &[Sta, Sta][..]), (4, &[Mask, Ora, Sta][..])] {
            build_room_sure(&bp, level, 1, level_is_palace(level), 0, &mut lists);
            let ops: Vec<_> = lists.fore.iter().map(|cmd| cmd.op).collect();
            assert_eq!(ops, expected, "level {level}");
        }
    }

    #[test]
    fn gameplay_draws_the_stored_sword_and_flask_phases_even_when_the_clock_changes() {
        let mut bp = Blueprint::from_bytes(&[0; BLUEPRINT_SIZE]).unwrap();
        bp.set_tile(1, 3, SWORD, 1);
        bp.set_tile(1, 4, FLASK, BOOST_POT | 2);
        let kid = KidState::default();
        let mut lists = DrawLists::new();
        for clock in [0, 27] {
            build_room(&bp, 1, 1, false, clock, Some(&kid), &mut lists);
            assert!(lists.back.iter().any(|cmd| cmd.coded_img == SWORDGLEAM1));
            assert_eq!(lists.mid[0].image, BUBBLE_FRAMES[2]);
        }
        // The explorer has no live timers and still animates from its clock.
        build_room_sure(&bp, 1, 1, false, 0, &mut lists);
        assert!(lists.back.iter().any(|cmd| cmd.coded_img == SWORDGLEAM0));
        assert_ne!(lists.mid[0].image, BUBBLE_FRAMES[2]);
    }
}
