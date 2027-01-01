//! Standing and running sword controls through the gameplay tick (CTRL.S).
mod common;

use pop_core::Engine;
use pop_core::anim::seqtable::SEQ_RUNNING;
use pop_core::combat::compute_enemy_alert;
use pop_core::game::character::Direction;
use pop_core::input::InputState;
use pop_core::render::bgdata::GATE;

fn encounter(distance: i16, closed_gate: bool) -> Engine {
    let mut bp = common::flat_level();
    bp.gd_start_block[0] = 6;
    bp.gd_start_face[0] = 0xff;
    if closed_gate {
        bp.set_tile(1, 3, GATE, 0);
    }
    let mut engine = common::play(2, bp);
    engine.kid.face = Direction::Right;
    engine.select_room(1);
    // GETOPDIST includes the character width when facing each other.
    engine.guard.x = engine.kid.x + distance - 13;
    engine.guard.reread_blocks();
    engine.guard.setup_char();
    assert!(engine.kid.has_sword);
    assert_eq!(engine.kid.dist_to_guard(&engine.guard), distance);
    assert_eq!(
        compute_enemy_alert(
            engine.active_bp.as_ref().unwrap(),
            2,
            &engine.kid,
            &engine.guard,
        ),
        if closed_gate { 1 } else { 2 }
    );
    engine
}

#[test]
fn shift_cannot_draw_across_a_closed_gate() {
    let mut engine = encounter(70, true);
    engine.kid.offguard = true;
    engine.set_input(InputState::ACTION);
    engine.tick();
    assert_eq!(engine.kid.sword_drawn, 0);
}

#[test]
fn standing_draws_automatically_or_on_shift_when_off_guard() {
    for (offguard, input, drawn) in [(false, 0, 2), (true, 0, 0), (true, InputState::ACTION, 2)] {
        let mut engine = encounter(89, false);
        engine.kid.offguard = offguard;
        engine.set_input(input);
        engine.tick();
        assert_eq!(
            engine.kid.sword_drawn, drawn,
            "offguard={offguard} input={input}"
        );
    }
}

#[test]
fn shift_cannot_extend_the_standing_draw_range() {
    let mut engine = encounter(90, false);
    engine.kid.offguard = true;
    engine.set_input(InputState::ACTION);
    engine.tick();
    assert_eq!(engine.kid.sword_drawn, 0);
}

#[test]
fn shift_released_during_sheathing_does_not_draw_again() {
    let mut engine = encounter(89, false);
    engine.tick();
    assert_eq!(engine.kid.sword_drawn, 2);
    engine.set_input(InputState::DOWN);
    for _ in 0..8 {
        engine.tick();
        if engine.kid.offguard {
            break;
        }
    }
    assert!(engine.kid.offguard);
    engine.set_input(InputState::ACTION);
    engine.tick();
    engine.set_input(0);
    for _ in 0..8 {
        engine.tick();
        if engine.kid.posn == 15 {
            break;
        }
    }
    assert_eq!(engine.kid.posn, 15);
    assert!(engine.kid.ctrl.clr_btn && !engine.kid.ctrl.btn);
    assert!(engine.kid.dist_to_guard(&engine.guard) < 90);
    engine.tick();
    assert_eq!(engine.kid.sword_drawn, 0);
    assert!(engine.kid.offguard);
}

#[test]
fn shift_while_running_keeps_the_kid_moving_with_sword_sheathed() {
    let mut engine = encounter(70, false);
    engine.kid.jump_seq(SEQ_RUNNING);
    engine.kid.anim_char(&mut engine.audio);
    assert!((4..=14).contains(&engine.kid.posn));
    let before = engine.kid.x;
    engine.set_input(InputState::RIGHT | InputState::ACTION);
    engine.tick();
    assert_eq!(engine.kid.sword_drawn, 0);
    assert!(engine.kid.x > before);
}
