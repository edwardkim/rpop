//! Enemy collision checks use the current image bounds without the Kid's CD history.

use super::GuardState;
use crate::anim::seqtable::{SEQ_BUMPENGBACK, SEQ_HALVE};
use crate::audio::{AudioQueue, SoundId};
use crate::game::character::Direction;
use crate::game::level::Blueprint;
use crate::physics::{
    ANGLE, BlockHit, CharacterEdges, add_dir_x, barrier_edges, block_edge, floor_y_for,
    gate_is_open, rdblock,
};
use crate::render::bgdata::{BLOCK, GATE, PANELWIF, SLICER};

impl GuardState {
    /// COLL.S ENEMYCOLL and DBarr2 (1389–1509).
    pub(super) fn check_back_collision(
        &mut self,
        bp: &Blueprint,
        edges: &CharacterEdges,
        audio: &mut AudioQueue,
    ) {
        if !self.alive || self.action != 1 || self.sword < 2 {
            return;
        }
        let bars = |tile: BlockHit| {
            tile.obj_id == PANELWIF
                || (tile.obj_id == GATE && !gate_is_open(tile.spec, edges.height))
        };
        let under = rdblock(bp, self.room, self.block_x, self.block_y);
        let (tile, column) = if under.obj_id == BLOCK || bars(under) {
            (under, self.block_x)
        } else if self.face == Direction::Right {
            let behind = rdblock(bp, under.room, under.bx - 1, under.by);
            if !bars(behind) {
                return;
            }
            // CHECKCOLL adjusts this edge to visible-room coordinates.
            (behind, self.block_x - 1)
        } else {
            return;
        };
        let Some((left, right)) = barrier_edges(tile.obj_id, column) else {
            return;
        };
        let overlap = match self.face {
            Direction::Left => edges.cd_right - left,
            Direction::Right => right - edges.cd_left,
        };
        if overlap > 0 {
            self.x = add_dir_x(self.x, self.face, overlap);
            self.jump_seq(SEQ_BUMPENGBACK);
            self.anim_char(audio);
            self.reread_blocks();
        }
    }

    /// COLL.S CHECKSLICE2 (1266–1309) tests the foot tile and then its
    /// right neighbor, regardless of facing. Merely touching an edge is safe.
    pub(super) fn check_slicer(
        &mut self,
        bp: &mut Blueprint,
        level_num: u8,
        edges: &CharacterEdges,
        audio: &mut AudioQueue,
    ) {
        let under = rdblock(bp, self.room, self.block_x, self.block_y);
        let right = rdblock(bp, under.room, under.bx + 1, under.by);
        for tile in [under, right] {
            if tile.obj_id != SLICER || tile.spec & 0x7f != 2 {
                continue;
            }
            // CHECKSLICE2 uses the resolved local column without AdjustScrn.
            let Some((left, right)) = barrier_edges(SLICER, tile.bx) else {
                continue;
            };
            if edges.cd_right <= left || edges.cd_left >= right {
                continue;
            }
            let loc = (tile.by * 10 + tile.bx) as usize;
            bp.set_spec(tile.room, loc, tile.spec | 0x80);
            if self.posn == 178 {
                return;
            }
            self.x = add_dir_x(block_edge(tile.bx) + ANGLE, self.face, 8);
            self.y = floor_y_for(self.block_y);
            if self.alive {
                self.kill(level_num, audio);
            } else {
                audio.push(SoundId::Splat);
            }
            self.jump_seq(SEQ_HALVE);
            self.anim_char(audio);
            return;
        }
    }
}
