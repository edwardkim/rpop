//! AUTO.S GenFight and CheckStab share RND with the rest of the game.
mod common;

use common::{flat_level, play};
use pop_core::Engine;
use pop_core::anim::seqtable::{SEQ_FASTSTRIKE, SEQ_GUARDENGARDE, SEQ_READYBLOCK};
use pop_core::combat::demo_kid_fight_input;
use pop_core::game::character::Direction::{Left, Right};

fn duel(distance: i16) -> Engine {
    let mut bp = flat_level();
    bp.gd_start_block[0] = 6;
    let mut engine = play(2, bp);
    engine.kid.x = 120;
    engine.kid.face = Right;
    engine.kid.sword_drawn = 2;
    engine.kid.jump_seq(SEQ_GUARDENGARDE);
    engine.kid.anim_char(&mut engine.audio);
    engine.kid.reread_blocks();
    engine.guard.x = engine.kid.x + distance - 13;
    engine.guard.face = Left;
    engine.guard.sword = 2;
    engine.guard.prog = 1;
    engine.guard.gd_timer = 0;
    engine.guard.jump_seq(SEQ_GUARDENGARDE);
    engine.guard.anim_char(&mut engine.audio);
    engine.guard.reread_blocks();
    assert_eq!(engine.guard.dist_to_kid(&engine.kid), distance);
    engine
}

fn guard_turn(engine: &mut Engine) -> u8 {
    engine.guard.tick(
        engine.active_bp.as_mut().unwrap(),
        engine.game.level_num,
        &mut engine.kid,
        2,
        &mut engine.mover,
        &mut engine.rng,
        &mut engine.audio,
    );
    engine.rng.next_u8()
}

#[test]
fn maybe_advance_precedes_the_pose_and_recovery_checks() {
    for (distance, prog, timer, next) in [
        (29, 1, 0, 138),
        (34, 1, 1, 138), // timer expires before MaybeAdvance
        (35, 1, 0, 23),
        (29, 1, 2, 23),
        (29, 0, 2, 138), // program zero ignores the timer
    ] {
        let mut engine = duel(distance);
        engine.guard.posn = 163;
        engine.guard.prog = prog;
        engine.guard.gd_timer = timer;
        assert_eq!(
            guard_turn(&mut engine),
            next,
            "distance {distance}, program {prog}"
        );
    }
    let mut engine = duel(29);
    engine.guard.refract = 2;
    assert_eq!(guard_turn(&mut engine), 138);
    assert_eq!(engine.guard.posn, 163);
}

#[test]
fn a_stunned_guard_still_rolls_for_block_then_strike() {
    for (pose, cooldown, next) in [
        (152, 0, 201),
        (153, 2, 138), // cooldown prevents only the strike
        (162, 0, 201),
        (151, 0, 23),
        (169, 0, 23),
        (158, 0, 138),
    ] {
        let mut engine = duel(28);
        engine.kid.posn = pose;
        engine.guard.action = 5;
        engine.guard.refract = cooldown;
        assert_eq!(guard_turn(&mut engine), next, "opponent pose {pose}");
    }
}

#[test]
fn block_gets_the_first_byte_and_the_shadow_uses_the_same_decisions() {
    let mut engine = duel(28);
    engine.kid.posn = 152;
    // For program 1, 23 passes the block test and 138 fails the strike test.
    assert_eq!(guard_turn(&mut engine), 201);
    assert_eq!(engine.guard.posn, 169);

    let mut engine = duel(28);
    engine.game.level_num = 12;
    engine.kid.posn = 152;
    engine.kid.offguard = false;
    engine.guard.char_id = 1;
    engine.guard.action = 5;
    assert_eq!(guard_turn(&mut engine), 201);
}

#[test]
fn demo_skips_the_rolls_before_engarde_and_against_an_unarmed_guard() {
    let mut engine = duel(24);
    for (pose, sword, strike) in [(149, 2, false), (166, 2, false), (158, 0, true)] {
        engine.kid.posn = pose;
        engine.guard.sword = sword;
        let input = demo_kid_fight_input(&engine.kid, &engine.guard, 2, &mut engine.rng);
        assert_eq!(input.action(), strike);
    }
    engine.guard.action = 5;
    engine.guard.posn = 102;
    let input = demo_kid_fight_input(&engine.kid, &engine.guard, 2, &mut engine.rng);
    assert_eq!(input.bits(), 0);
    assert_eq!(engine.rng.next_u8(), 23);
}

fn kid_lunge(engine: &mut Engine) {
    engine.kid.jump_seq(SEQ_FASTSTRIKE);
    for _ in 0..3 {
        engine.kid.anim_char(&mut engine.audio);
    }
    assert_eq!(engine.kid.posn, 153);
}

#[test]
fn checkstab_uses_one_extra_draw_only_when_the_guard_is_hit() {
    // The main loop takes 23. Suppress MaybeStrike to isolate CheckStab's 138.
    for (kid_strikes, hp, next) in [(true, 2, 201), (true, 1, 201), (false, 2, 138)] {
        let mut engine = duel(21);
        engine.guard.hp = hp;
        engine.guard.refract = 3;
        engine.guard.jump_seq(SEQ_FASTSTRIKE);
        for _ in 0..3 {
            engine.guard.anim_char(&mut engine.audio);
        }
        if kid_strikes {
            kid_lunge(&mut engine);
        }
        let before = engine.kid.hp;
        engine.tick();
        if kid_strikes {
            // Simultaneous lunges favor Kid, even on a killing blow.
            assert_eq!((engine.kid.hp, engine.guard.hp), (before, hp - 1));
            assert_eq!(engine.guard.refract, 20);
        } else {
            assert_eq!((engine.kid.hp, engine.guard.hp), (before - 1, hp));
        }
        assert_eq!(engine.rng.next_u8(), next);
    }
}

#[test]
fn a_skeleton_hit_counts_even_without_damage_but_a_parry_does_not() {
    for parry in [false, true] {
        let mut engine = duel(21);
        kid_lunge(&mut engine);
        engine.guard.char_id = 4;
        engine.guard.refract = 3;
        let before = engine.guard.hp;
        if parry {
            engine.guard.jump_seq(SEQ_READYBLOCK);
            engine.guard.anim_char(&mut engine.audio);
        }
        engine.tick();
        assert_eq!(engine.guard.hp, before);
        if parry {
            assert_eq!(engine.guard.posn, 161);
            assert_eq!(engine.rng.next_u8(), 138);
        } else {
            assert_eq!(engine.guard.posn, 172);
            assert_eq!(engine.rng.next_u8(), 201);
        }
    }
}
