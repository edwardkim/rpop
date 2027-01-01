//! Cross-system gameplay checks using small, synthetic levels.
mod common;

use common::{flat_level, play};
use pop_core::Engine;
use pop_core::anim::seqtable::{SEQ_FREEFALL, SEQ_STAND, SEQ_STRIKE};
use pop_core::game::character::Direction::{Left, Right};
use pop_core::render::bgdata::{SPACE, TORCH};

#[test]
fn arriving_guard_starts_acting_on_the_following_tick() {
    let mut bp = flat_level();
    bp.room_links[0].left = 2;
    bp.room_links[1].right = 1;
    bp.gd_start_block[1] = 5;
    let mut engine = play(2, bp);
    engine.kid.x = 50;
    engine.kid.face = Left;
    engine.kid.jump_seq(SEQ_STAND);
    engine.tick();
    assert_eq!((engine.kid.room, engine.guard.room), (2, 2));
    assert!(engine.guard.active);
    assert_eq!(engine.guard.sword, 0);
    engine.tick();
    assert_eq!(engine.guard.sword, 2);
}

#[test]
fn a_strike_at_the_threshold_lands_before_the_room_change() {
    let mut bp = flat_level();
    bp.room_links[0].left = 2;
    bp.room_links[1].right = 1;
    bp.gd_start_block[0] = 0;
    bp.gd_start_face[0] = 0xff;
    bp.gd_start_block[1] = 5; // no transfer of the previous guard into room 2
    let mut engine = play(2, bp);
    engine.kid.x = 50;
    engine.kid.face = Left;
    engine.kid.jump_seq(SEQ_STAND);
    engine.guard.x = 65;
    engine.guard.sword = 2;
    engine.guard.jump_seq(SEQ_STRIKE);
    for _ in 0..4 {
        engine.guard.anim_char(&mut engine.audio);
    }
    assert_eq!(engine.guard.posn, 153);
    engine.tick();
    assert!(
        !engine.kid.alive,
        "the old guard should hit the unarmed Kid"
    );
    assert_eq!(engine.kid.hp, 0);
}

#[test]
fn vizier_defeat_announces_time_once_with_or_without_a_level_banner() {
    for via_level_12 in [true, false] {
        let mut bp = flat_level();
        bp.gd_start_block[0] = 2;
        let mut engine = play(13, bp);
        if via_level_12 {
            let mut previous = flat_level();
            previous.kid_start_scrn = 23;
            engine.levels.insert(12, previous);
            engine.select_level(12);
            let before_cut = engine.remaining_ticks;
            engine.tick();
            assert_eq!(engine.current_level(), 13);
            assert_eq!(engine.level_banner_ticks, 0);
            assert_eq!(engine.remaining_ticks, before_cut);
        }
        let before_hit = engine.remaining_ticks;
        engine.guard.kill(13, &mut engine.audio);
        engine.tick();
        assert_eq!(engine.remaining_ticks, before_hit);
        if !via_level_12 {
            // SHOWTIME waits for the level announcement to finish.
            assert_eq!(engine.level_banner_ticks, 19);
            assert_eq!(engine.time_banner_ticks, 0);
            for _ in 0..19 {
                engine.tick();
            }
        }
        assert_eq!(engine.time_banner_ticks, 25);
        assert_eq!(engine.level_banner_ticks, 0);
        for _ in 0..25 {
            engine.tick();
        }
        assert_eq!(engine.time_banner_ticks, 0);
        assert_eq!(engine.remaining_ticks, before_hit);
    }
}

#[test]
fn plunge_stays_in_room_one_until_the_vertical_coordinate_wraps() {
    let mut bp = flat_level();
    bp.room_links[0].down = 3;
    for col in 0..10 {
        bp.set_tile(3, col, SPACE, 0);
    }
    let mut engine = play(6, bp);
    engine.levels.insert(7, flat_level());
    engine.kid.x = 128;
    engine.kid.block_y = 3;
    engine.kid.y = 182;
    engine.kid.vel_y = 10;
    engine.kid.action = 4;
    engine.kid.jump_seq(SEQ_FREEFALL);
    for y in [195, 211, 230, 252] {
        engine.tick();
        assert_eq!((engine.current_level(), engine.kid.room), (6, 1));
        assert_eq!(engine.kid.y, y);
    }
    engine.tick();
    assert_eq!(engine.current_level(), 7);
}

#[test]
fn only_the_visible_rooms_torches_advance_the_random_stream() {
    let mut bp = flat_level();
    bp.set_tile(1, 2, TORCH, 0);
    bp.set_tile(1, 7, TORCH, 0);
    bp.set_tile(2, 4, TORCH, 0);
    let mut engine = play(2, bp);
    // GRAFIX.S RND from zero gives 23, 138 (initial phases), 201 (main
    // loop), 4 and 43 (flames), then 238. Rendering cannot advance RND.
    let tiles = |e: &Engine| {
        let bp = e.active_bp.as_ref().unwrap();
        [(1, 2), (1, 7), (2, 4)].map(|(room, loc)| bp.tile(room, loc).unwrap().1)
    };
    assert_eq!(tiles(&engine), [10, 7, 0]);
    engine.set_color_mode(false);
    engine.tick();
    assert_eq!(tiles(&engine), [4, 8, 0]);
    assert_eq!(engine.rng.next_u8(), 238);
}

#[test]
fn opponent_distance_only_adjusts_for_width_in_front() {
    let mut engine = Engine::new();
    let kid = &mut engine.kid;
    let guard = &mut engine.guard;
    guard.active = true;
    guard.alive = true;
    guard.room = kid.room;
    kid.x = 125;
    for (dx, expected) in [
        (-130, -127),
        (-5, -5),
        (0, 13),
        (113, 126),
        (114, 114),
        (130, 127),
    ] {
        kid.face = Right;
        guard.face = Left;
        guard.x = kid.x + dx;
        assert_eq!(kid.dist_to_guard(guard), expected, "kid, dx={dx}");
        assert_eq!(guard.dist_to_kid(kid), expected, "guard, dx={dx}");
    }
    guard.x = kid.x + 8;
    guard.face = Right;
    assert_eq!(kid.dist_to_guard(guard), 8);
    assert_eq!(guard.dist_to_kid(kid), -8);
    guard.room = kid.room + 1;
    assert_eq!(kid.dist_to_guard(guard), 127);
    assert_eq!(guard.dist_to_kid(kid), 127);
}
