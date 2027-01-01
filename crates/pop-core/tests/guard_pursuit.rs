//! Combat falls and the guard's decision at the edge (CTRL.S startfall, AUTO.S FollowKid).
mod common;

use common::{flat_level, play};
use pop_core::Engine;
use pop_core::anim::seqtable::{
    SEQ_ADVANCE, SEQ_GUARDENGARDE, SEQ_HANG, SEQ_HANGSTRAIGHT, SEQ_STAND,
};
use pop_core::game::character::Direction::{Left, Right};
use pop_core::physics::floor_y_for;
use pop_core::render::bgdata::{BLOCK, FLOOR, GATE, LOOSE, PANELWOF, SLICER, SPACE, SPIKES};

#[test]
fn only_a_combat_fall_starts_pursuit() {
    for (seq, pending, expected) in [
        (SEQ_STAND, false, false),
        (SEQ_STAND, true, true),
        (SEQ_GUARDENGARDE, false, true),
    ] {
        let mut bp = flat_level();
        bp.blue_type[..10].fill(SPACE);
        let mut engine = play(2, bp);
        engine.kid.dropped_out = pending;
        engine.kid.sword_drawn = if seq == SEQ_STAND { 0 } else { 2 };
        engine.kid.jump_seq(seq);
        engine.kid.anim_char(&mut engine.audio);
        engine.tick();
        assert_eq!((engine.kid.block_y, engine.kid.action), (1, 3));
        assert_eq!(engine.kid.sword_drawn, 0);
        assert_eq!(engine.kid.dropped_out, expected, "sequence {seq}");
    }
}

fn pursuit(front: u8, below: u8, kid_row: i16) -> Engine {
    let mut bp = flat_level();
    bp.gd_start_block[0] = 3;
    let mut engine = play(2, bp);
    let bp = engine.active_bp.as_mut().unwrap();
    bp.set_tile(1, 4, front, 0);
    bp.set_tile(1, 14, below, 0);
    engine.kid.dropped_out = true;
    engine.kid.has_sword = false;
    engine.kid.face = Right;
    engine.kid.x = 170;
    engine.kid.block_y = kid_row;
    engine.kid.y = floor_y_for(kid_row);
    engine.kid.jump_seq(SEQ_STAND);
    engine.kid.anim_char(&mut engine.audio);
    engine.kid.reread_blocks();
    // In frame 158 the guard's feet are at 107, the start of block 3.
    engine.guard.x = 120;
    engine.guard.sword = 2;
    engine.guard.jump_seq(SEQ_GUARDENGARDE);
    engine.guard.anim_char(&mut engine.audio);
    engine.guard.reread_blocks();
    assert_eq!((engine.guard.block_x, engine.guard.posn), (3, 158));
    engine
}

#[test]
fn obstacles_or_an_unsafe_landing_cancel_pursuit_and_cause_one_retreat() {
    for (front, below, row) in [
        (BLOCK, FLOOR, 1),
        (PANELWOF, FLOOR, 1),
        (GATE, FLOOR, 1),
        (SPACE, SPACE, 1),
        (SPACE, SPIKES, 1),
        (SPACE, LOOSE, 1),
        (SPACE, SLICER, 1),
        (SPACE, FLOOR, 2),
    ] {
        let mut engine = pursuit(front, below, row);
        engine.tick();
        assert!(
            !engine.kid.dropped_out,
            "front {front}, below {below}, row {row}"
        );
        assert_eq!((engine.guard.posn, engine.guard.x), (160, 117));
        for _ in 0..3 {
            engine.tick();
        }
        assert_eq!(
            (engine.guard.sword, engine.guard.posn),
            (0, 166),
            "front {front}, below {below}, row {row}"
        );
    }
}

#[test]
fn guard_checks_kids_row_only_at_the_edge() {
    let mut engine = pursuit(FLOOR, SPIKES, 2);
    engine.tick();
    assert_eq!((engine.guard.posn, engine.guard.x), (163, 122));
    assert!(engine.kid.dropped_out);
}

#[test]
fn an_unsafe_drop_cancels_pursuit_even_mid_step() {
    let mut engine = pursuit(FLOOR, FLOOR, 1);
    let bp = engine.active_bp.as_mut().unwrap();
    bp.set_tile(1, 5, SPACE, 0);
    bp.set_tile(1, 15, LOOSE, 0);
    engine.guard.jump_seq(SEQ_ADVANCE);
    engine.guard.anim_char(&mut engine.audio);
    engine.guard.reread_blocks();
    assert_eq!((engine.guard.block_x, engine.guard.posn), (4, 163));
    engine.tick();
    assert!(!engine.kid.dropped_out);
    assert_eq!(engine.guard.posn, 164); // Finish the current step.
}

#[test]
fn guard_waits_while_kid_is_hanging_or_visible_across_a_gap() {
    for seq in [SEQ_HANG, SEQ_HANGSTRAIGHT, SEQ_STAND] {
        let mut engine = pursuit(SPACE, SPIKES, if seq == SEQ_STAND { 0 } else { 1 });
        engine.kid.jump_seq(seq);
        engine.tick();
        assert_eq!((engine.guard.posn, engine.guard.x), (170, 120));
        assert!(engine.kid.dropped_out);
    }
}

#[test]
fn guard_waits_until_the_tick_after_the_combat_fall() {
    let mut engine = pursuit(SPACE, FLOOR, 0);
    engine.kid.x = 137;
    engine.kid.has_sword = true;
    engine.kid.sword_drawn = 2;
    engine.kid.dropped_out = false;
    engine.kid.jump_seq(SEQ_GUARDENGARDE);
    engine.kid.anim_char(&mut engine.audio);
    engine.kid.reread_blocks();
    assert_eq!(engine.kid.block_x, 4);
    // EnemyAlert was computed before the Kid dropped to row 1.
    engine.tick();
    assert!(engine.kid.dropped_out);
    assert_eq!(engine.kid.block_y, 1);
    assert_eq!((engine.guard.posn, engine.guard.x), (170, 120));
    engine.tick();
    assert_eq!((engine.guard.posn, engine.guard.x), (163, 122));
}

#[test]
fn safe_one_storey_drop_ends_pursuit_when_the_guard_steps_off() {
    for (face, x, front, falling_x) in [(Right, 120, 4, 127), (Left, 107, 2, 100)] {
        let mut engine = pursuit(FLOOR, FLOOR, 1);
        let bp = engine.active_bp.as_mut().unwrap();
        bp.set_tile(1, front, SPACE, 0);
        engine.guard.face = face;
        engine.guard.x = x;
        engine.guard.reread_blocks();
        for _ in 0..2 {
            engine.tick();
            assert!(engine.kid.dropped_out);
        }
        engine.tick();
        assert_eq!((engine.guard.block_y, engine.guard.posn), (1, 102));
        assert_eq!((engine.guard.x, engine.guard.sword), (falling_x, 0));
        assert!(!engine.kid.dropped_out);
        for _ in 0..5 {
            engine.tick();
        }
        assert!(engine.guard.alive);
        assert_eq!((engine.guard.y, engine.guard.sword), (floor_y_for(1), 2));
    }
}

#[test]
fn falling_backwards_does_not_clear_an_existing_pursuit() {
    let mut engine = pursuit(FLOOR, FLOOR, 1);
    engine.kid.jump_seq(SEQ_HANG);
    let bp = engine.active_bp.as_mut().unwrap();
    bp.set_tile(1, 3, SPACE, 0);
    bp.set_tile(1, 13, SPACE, 0);
    engine.guard.vel_x = -1;
    engine.tick();
    assert_eq!((engine.guard.x, engine.guard.posn), (118, 102));
    // Passing over more empty space must not restart the fall.
    for _ in 0..3 {
        engine.tick();
    }
    assert_eq!((engine.guard.block_y, engine.guard.posn), (1, 105));
    assert!(engine.kid.dropped_out);
}

#[test]
fn a_room_cut_preserves_the_flag_until_a_guard_decides_or_the_level_restarts() {
    let mut bp = flat_level();
    bp.room_links[0].left = 2;
    let mut engine = play(2, bp);
    engine.kid.dropped_out = true;
    engine.kid.x = 50;
    engine.kid.face = Left;
    engine.kid.jump_seq(SEQ_STAND);
    engine.tick();
    assert_eq!(engine.kid.room, 2);
    assert!(engine.kid.dropped_out);
    engine.select_level(2);
    assert!(!engine.kid.dropped_out);
}
