//! Character clipping shared by SETUPKID and SETUPSHAD (TOPCTRL.S:803–860).

use super::{BLOCK_TOP, CharacterEdges, KidState, get_block_x, get_block_y, is_space, rdblock};
use crate::combat::GuardState;
use crate::game::character::Direction;
use crate::game::level::{Blueprint, ROOM_COLS};
use crate::render::bgdata::{BLOCK, EXIT, PANELWIF, PANELWOF, ROW_DY};
use crate::render::room::exit_door_top;
use crate::video::{ClipRect, ImageTable};

pub(super) const MIRROR_LEFT: i16 = 4 * 4 + 1; // mirx * 4 + 1 in HGR bytes
const FLOOR_HEIGHT: i16 = 15; // GAMEEQ.S:657

/// GETEDGES and character state at the time CROPCHAR runs.
struct Crop {
    room: u8,
    block_y: i16,
    posn: u8,
    action: u8,
    face: Direction,
    sword: u8,
    y: i16,
    top: i16,
    top_block: i16,
    left_block: i16,
    right_block: i16,
    cd_left: i16,
    cd_right: i16,
}

impl KidState {
    /// CROPCHAR uses the cached image and collision edges from GETEDGES.
    pub fn compute_crop_rect(&self, bp: &Blueprint) -> ClipRect {
        self.crop().rect(bp)
    }

    pub(crate) fn covers_tile(&self, x: i16, y: i16) -> bool {
        self.posn != 0 && self.crop().covers_tile(x, y)
    }

    fn crop(&self) -> Crop {
        Crop {
            room: self.room,
            block_y: self.block_y,
            posn: self.posn,
            action: self.action,
            face: self.face,
            sword: self.sword_drawn,
            y: self.fchar_y,
            top: self.top_ej,
            top_block: self.top_block,
            left_block: self.left_block,
            right_block: self.right_block,
            cd_left: self.cd_left_ej,
            cd_right: self.cd_right_ej,
        }
    }
}

impl GuardState {
    pub(crate) fn compute_crop_rect(
        &self,
        bp: &Blueprint,
        level: u8,
        tables: &[Option<&ImageTable>],
    ) -> ClipRect {
        let mut clip = self.crop(tables).rect(bp);
        // TOPCTRL.S:843–858 applies the mirror edge after normal clipping.
        if self.char_id == 1 && level == 4 && self.room == 4 {
            clip.left = MIRROR_LEFT;
        }
        clip
    }

    pub(crate) fn covers_tile(&self, x: i16, y: i16, tables: &[Option<&ImageTable>]) -> bool {
        self.crop(tables).covers_tile(x, y)
    }

    fn crop(&self, tables: &[Option<&ImageTable>]) -> Crop {
        // GETEDGES runs before DRAWGUARD shifts the uniform's color by one pixel.
        let edges = CharacterEdges::new(self.frame, self.fchar_x, self.face, tables);
        let top = edges.top(self.fchar_y);
        Crop {
            room: self.room,
            block_y: self.block_y,
            posn: self.posn,
            action: self.action,
            face: self.face,
            sword: self.sword,
            y: self.fchar_y,
            top,
            top_block: get_block_y(top),
            left_block: get_block_x(edges.left),
            right_block: get_block_x(edges.right),
            cd_left: edges.cd_left,
            cd_right: edges.cd_right,
        }
    }
}

impl Crop {
    fn rect(&self, bp: &Blueprint) -> ClipRect {
        let mut clip = ClipRect::FULL_SCREEN;
        // A valid stair mask returns immediately (CTRLSUBS.S:1313–1331).
        if (224..=228).contains(&self.posn)
            && let Some(top) = door_top(bp, self.room)
            && top + 2 < self.y
        {
            clip.top = top + 2;
            return clip;
        }
        if let Some(top) = self.ceiling(bp) {
            clip.top = top;
        }

        // Panels use the left collision edge. Hanging right bypasses the head
        // test. Solid walls use the right collision edge (CTRLSUBS.S:1386–1478).
        let left = get_block_x(self.cd_left);
        let foot = rdblock(bp, self.room, left, self.block_y);
        if matches!(foot.obj_id, PANELWOF | PANELWIF)
            && ((self.face == Direction::Right && self.action == 2)
                || matches!(
                    rdblock(bp, self.room, left, self.top_block).obj_id,
                    BLOCK | PANELWOF | PANELWIF
                ))
        {
            clip.right = foot.bx * 4 + 4;
            return clip;
        }
        let right = get_block_x(self.cd_right);
        if rdblock(bp, self.room, right, self.block_y).obj_id == BLOCK {
            let head = rdblock(bp, self.room, right, self.top_block);
            if head.obj_id == BLOCK && head.room == self.room {
                clip.right = head.bx * 4;
            }
        }
        clip
    }

    fn horizontal_bounds(&self) -> (i16, i16) {
        // QUICKFG widens the image bounds on the sword side before CROPCHAR.
        let mut left = self.left_block;
        let mut right = self.right_block;
        if self.sword >= 2 {
            match self.face {
                Direction::Left => left -= 1,
                Direction::Right => right += 1,
            }
        }
        (left, right)
    }

    // CTRLSUBS.S:1258–1300 marks these cells in fredbuf for LISTTORCHES.
    fn covers_tile(&self, x: i16, y: i16) -> bool {
        let (left, right) = self.horizontal_bounds();
        (left..=right).contains(&x) && (self.top_block..=get_block_y(self.y)).contains(&y)
    }

    fn ceiling(&self, bp: &Blueprint) -> Option<i16> {
        let (left, right) = self.horizontal_bounds();
        let solid = |x| {
            let obj = rdblock(bp, self.room, x, self.top_block).obj_id;
            obj == BLOCK || !is_space(obj)
        };
        // A ceiling-touch jump requires only the left corner (CTRLSUBS.S:1333–1366).
        let touching = self.action == 0 && matches!(self.posn, 79 | 81);
        if !solid(left) || (!touching && !solid(right)) {
            return None;
        }
        let row_top = *BLOCK_TOP[1..].get(self.block_y as usize)?;
        // Row zero bypasses both height comparisons (CTRLSUBS.S:1367–1384).
        (self.block_y == 0 || (row_top < self.y && row_top - FLOOR_HEIGHT < self.top))
            .then_some(row_top)
    }
}

/// During a climb, recover the last doortop written by DRAWEXITB. SURE visits
/// bottom rows first and reads EXIT from the preceding tile. Column nine cannot
/// accommodate the door, and column zero can use the neighboring room's tile.
fn door_top(bp: &Blueprint, room: u8) -> Option<i16> {
    for (row, &dy) in ROW_DY.iter().enumerate() {
        for col in (0..ROOM_COLS - 1).rev() {
            let hit = rdblock(bp, room, col as i16 - 1, row as i16);
            if hit.obj_id == EXIT
                && let Some(top) = exit_door_top(i16::from(dy), hit.spec)
            {
                return Some(top);
            }
        }
    }
    None
}
