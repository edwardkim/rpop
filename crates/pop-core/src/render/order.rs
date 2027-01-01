//! FRAMEADV.S FAST, drawobjs and sortlist. A falling floor expands to
//! several blits only after it has been ordered against whole characters.

use super::lists::{DrawLists, MidCmd};
use crate::combat::GuardState;
use crate::game::level::Blueprint;
use crate::physics::{CharacterEdges, KidState, get_block_x, get_block_y};
use crate::video::ImageTable;
use std::ops::Range;

const OFFSCREEN: u8 = 30;
const IMPACT: u8 = 255;

// CTRLSUBS.S INDEXBLOCK. The row above the room returns the column itself.
fn index_block(x: i16, y: i16) -> u8 {
    if y < 0 {
        x as u8
    } else if y >= 3 || !(0..10).contains(&x) {
        OFFSCREEN
    } else {
        (10 * y + x) as u8
    }
}

// INDEXCHAR: the column adjustment tests CharPosn, even for action 1.
fn index_char(action: u8, pose: u8, block: (i16, i16), left: i16, bottom: i16) -> u8 {
    let (x, y) = if action == 1 {
        (left, get_block_y(i16::from(bottom as u8)))
    } else {
        block
    };
    let shift = matches!(pose, 2..=4 | 6 | 135..=148);
    index_block(x - i16::from(shift), y)
}

#[derive(Clone, Debug)]
struct Object {
    index: u8,
    y: u8,
    shadow: bool,
    commands: Range<usize>,
}

impl Object {
    // FAST draws index 30 first, then rows 2, 1, 0 from left to right,
    // then the impact stars. Other indices are never visited.
    fn visit(&self) -> u8 {
        match self.index {
            OFFSCREEN => 0,
            20..=29 => self.index - 19,
            10..=19 => self.index + 1,
            0..=9 => self.index + 21,
            _ => IMPACT,
        }
    }
}

#[derive(Default, Debug, Clone)]
pub(super) struct ObjectList {
    entries: Vec<Object>,
    sorted: Vec<MidCmd>,
    last_index: u8,
}

impl ObjectList {
    pub(super) fn clear(&mut self) {
        self.entries.clear();
        self.sorted.clear();
        // GRAFIX.S ZEROLSTS clears objX but leaves FCharIndex intact.
    }

    fn push(&mut self, index: u8, y: i16, shadow: bool, commands: Range<usize>) {
        if index <= OFFSCREEN || index == IMPACT {
            self.entries.push(Object {
                index,
                y: y as u8,
                shadow,
                commands,
            });
        }
    }

    pub(super) fn bubble(&mut self, start: usize, index: usize) {
        // RedBlockFast emits drawma before drawobjs. A bubble is already
        // first in its cell and cannot be crossed by any unsigned objY.
        self.push(index as u8, 255, false, start..start + 1);
    }

    fn actor(&mut self, index: u8, shadow: bool, hit: bool, mid: &[MidCmd], start: usize) {
        self.last_index = index;
        for (i, cmd) in mid.iter().enumerate().skip(start) {
            // SETUPSWORD keeps the owner's FCharIndex but has its own Y.
            // The actor emitters append the optional impact star last.
            let cell = if hit && i + 1 == mid.len() {
                IMPACT
            } else {
                index
            };
            self.push(cell, cmd.yco, shadow && i == start, i..i + 1);
        }
    }

    fn finish(&mut self, mid: &mut Vec<MidCmd>) {
        self.entries.sort_by_key(Object::visit);
        // FRAMEADV.S:2135–2206 clears "switches" but never increments it,
        // so the source makes exactly one pass from the end of each cell.
        // Only TypeShad in the later slot is exempt, not TypeGd or a sword.
        for i in (1..self.entries.len()).rev() {
            let later = &self.entries[i];
            let earlier = &self.entries[i - 1];
            if later.index == earlier.index && !later.shadow && later.y > earlier.y {
                self.entries.swap(i, i - 1);
            }
        }
        for object in &self.entries {
            self.sorted.extend_from_slice(&mid[object.commands.clone()]);
        }
        std::mem::swap(mid, &mut self.sorted);
    }
}

impl DrawLists {
    /// ATM indexes the slab by its visible anchor, before DrawFF applies
    /// the different offsets for the A, D and B sections.
    pub(crate) fn record_falling_floor(&mut self, start: usize, x: u8, y: i16) {
        let index = index_block(i16::from(x / 4), get_block_y(y));
        self.objects.last_index = index;
        self.objects.push(index, y, false, start..self.mid.len());
    }

    /// TOPCTRL.S addchars follows ADDMOBS and precedes FAST.
    pub(crate) fn add_characters(
        &mut self,
        bp: &Blueprint,
        level: u8,
        room: u8,
        kid: &KidState,
        guard: &GuardState,
        tables: &[Option<&ImageTable>],
    ) {
        if level == 4 {
            let start = self.mid.len();
            kid.push_mirror_reflection(bp, self);
            if start != self.mid.len() {
                // MISC.S REFLECTION skips INDEXCHAR and inherits FCharIndex.
                self.objects.push(
                    self.objects.last_index,
                    kid.fchar_y,
                    false,
                    start..self.mid.len(),
                );
            }
        }
        if guard.active && guard.room == room {
            let start = self.mid.len();
            guard.push_to_draw_lists_with_tables(bp, level, tables, self);
            let left = if guard.action == 1 {
                let edges = CharacterEdges::new(guard.frame, guard.fchar_x, guard.face, tables);
                get_block_x(edges.left)
            } else {
                guard.block_x
            };
            let index = index_char(
                guard.action,
                guard.posn,
                (guard.block_x, guard.block_y),
                left,
                guard.fchar_y,
            );
            self.objects.actor(
                index,
                guard.char_id == 1,
                guard.hit_star_ticks > 0,
                &self.mid,
                start,
            );
        }
        let start = self.mid.len();
        kid.push_to_draw_lists(bp, guard.kid_eor_flicker(), self);
        let index = index_char(
            kid.action,
            kid.posn,
            (kid.block_x, kid.block_y),
            kid.left_block,
            kid.fchar_y,
        );
        self.objects
            .actor(index, false, kid.hit_star_ticks > 0, &self.mid, start);
        self.objects.finish(&mut self.mid);
    }
}
