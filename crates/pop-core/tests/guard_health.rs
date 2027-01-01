//! Guard health across room cuts (AUTO.S UPDATEGUARD, TRANSFERGUARD and ADDGUARD).
mod common;

use common::{flat_level, play};
use pop_core::anim::seqtable::{SEQ_MSCURRY, SEQ_STAND};
use pop_core::audio::AudioQueue;
use pop_core::combat::GuardState;
use pop_core::game::character::Direction::{Left, Right};

#[test]
fn a_guard_left_behind_recovers_at_the_saved_position() {
    let mut bp = flat_level();
    bp.room_links[0].left = 2;
    bp.room_links[1].right = 1;
    bp.gd_start_block[0] = 7;
    let mut engine = play(2, bp);
    assert_eq!(engine.guard.hp, 3);
    engine.guard.hp = 1;
    engine.guard.x -= 8;
    let saved_x = engine.guard.x;
    engine.kid.x = 50;
    engine.kid.face = Left;
    engine.kid.jump_seq(SEQ_STAND);
    engine.tick();
    assert_eq!(engine.kid.room, 2);
    assert!(!engine.guard.active);
    engine.kid.x = 210;
    engine.kid.face = Right;
    // Two ticks of cut cooldown, then return across the right edge.
    for _ in 0..3 {
        engine.tick();
    }
    assert_eq!((engine.kid.room, engine.guard.room), (1, 1));
    assert!(engine.guard.active && engine.guard.alive);
    assert_eq!(engine.guard.x, saved_x);
    assert_eq!(engine.guard.hp, 3);
}

#[test]
fn strength_uses_the_previous_program_before_loading_the_new_one() {
    let mut bp = flat_level();
    bp.gd_start_block[..3].fill(5);
    bp.gd_start_prog[..3].copy_from_slice(&[2, 4, 3]);
    let mut guard = GuardState::default();
    guard.spawn_for_room(&bp, 4, 1);
    guard.on_room_cut(&bp, 4, 1, 2, Some(1));
    // Only program 4 grants an extra point. ADDGUARD reads it on the next spawn.
    assert_eq!((guard.hp, guard.prog), (3, 4));
    guard.hp = 1;
    guard.on_room_cut(&bp, 4, 2, 3, Some(1));
    assert_eq!((guard.hp, guard.prog), (4, 3));
    guard.on_room_cut(&bp, 4, 3, 2, Some(0));
    assert_eq!((guard.hp, guard.prog), (3, 4));
    guard.on_room_cut(&bp, 4, 2, 4, Some(1));
    assert!(!guard.active);
    guard.on_room_cut(&bp, 4, 4, 2, Some(0));
    assert_eq!((guard.hp, guard.prog), (4, 4));
    bp.gd_start_block[4] = 5;
    bp.gd_start_prog[4] = 0xff;
    guard.on_room_cut(&bp, 4, 2, 5, Some(1));
    assert_eq!((guard.hp, guard.prog), (4, 3));
}

#[test]
fn pursuit_keeps_damage_until_the_guard_is_left_behind() {
    let mut bp = flat_level();
    bp.gd_start_block[0] = 8;
    let mut guard = GuardState::default();
    guard.spawn_for_room(&bp, 2, 1);
    guard.hp = 1;
    guard.sword = 2;
    guard.on_room_cut(&bp, 2, 1, 2, Some(1));
    assert_eq!((guard.room, guard.hp, guard.sword), (2, 1, 2));
    guard.on_room_cut(&bp, 2, 2, 3, Some(1));
    assert!(!guard.active);
    guard.on_room_cut(&bp, 2, 3, 2, Some(0));
    assert_eq!((guard.room, guard.hp, guard.sword), (2, 3, 0));
}

#[test]
fn dead_guards_and_vizier_stay_dead_on_return() {
    let mut bp = flat_level();
    bp.gd_start_block[0] = 5;
    for (level, pose) in [(2, 177), (2, 178), (2, 185), (13, 185)] {
        let mut guard = GuardState::default();
        guard.spawn_for_room(&bp, level, 1);
        guard.kill(level, &mut AudioQueue::new());
        guard.posn = pose;
        guard.on_room_cut(&bp, level, 1, 2, Some(1));
        guard.on_room_cut(&bp, level, 2, 1, Some(0));
        assert!(guard.active && !guard.alive);
        assert_eq!((guard.hp, guard.posn), (0, pose));
    }
}

#[test]
fn skeleton_and_vizier_return_with_level_strength() {
    let mut bp = flat_level();
    bp.gd_start_block[0] = 5;
    for (level, id, hp, sword) in [(3, 4, 3, 2), (13, 3, 6, 0)] {
        let mut guard = GuardState::default();
        guard.spawn_for_room(&bp, level, 1);
        guard.hp = 1;
        guard.on_room_cut(&bp, level, 1, 2, Some(1));
        guard.on_room_cut(&bp, level, 2, 1, Some(0));
        assert_eq!((guard.char_id, guard.hp, guard.sword), (id, hp, sword));
    }
}

#[test]
fn shadow_and_mouse_are_never_saved_as_guards() {
    let bp = flat_level();
    for (level, id, seq) in [(4, 1, SEQ_STAND), (8, 24, SEQ_MSCURRY)] {
        let mut guard = GuardState::default();
        guard.spawn_special(id, 1, 140, 55, 0, Left, seq, 1, 0);
        guard.on_room_cut(&bp, level, 1, 2, Some(1));
        assert!(guard.saved_rooms[0].is_none());
        guard.on_room_cut(&bp, level, 2, 1, Some(0));
        assert!(!guard.active);
    }
}
