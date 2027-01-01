//! GRAFIX.S SETCENTER, CVTPDL, JREAD and GETSELECT in the main loop.
mod common;

use common::{flat_level, play};
use pop_core::Engine;
use pop_core::input::InputState as Key;

fn sample(engine: &mut Engine, x: u8, y: u8, keys: u16) -> (i8, i8, bool) {
    engine.joystick.set_axes(x, y);
    engine.set_input(keys);
    engine.tick();
    let controls = engine.kid.ctrl;
    (controls.raw_x, controls.raw_y, controls.btn)
}

#[test]
fn the_lower_threshold_is_neutral_but_the_upper_one_is_positive() {
    for (x, y, dx, dy) in [
        (29, 16, -1, -1),
        (30, 17, 0, 0),
        (40, 32, 0, 0),
        (49, 46, 0, 0),
        (50, 47, 1, 1),
        (29, 47, -1, 1),
        (50, 16, 1, -1),
    ] {
        let mut engine = play(3, flat_level());
        assert!(engine.joystick.calibrate(40, 32));
        assert_eq!(
            sample(&mut engine, x, y, Key::LEFT | Key::UP),
            (dx, dy, false)
        );
    }
}

#[test]
fn reversing_an_axis_survives_restart_and_recalibration_clears_both() {
    let mut engine = play(3, flat_level());
    engine.joystick.calibrate(35, 35);
    assert!(engine.joystick.flip_x());
    assert_eq!(sample(&mut engine, 70, 0, Key::ACTION), (-1, -1, true));
    assert!(engine.joystick.flip_y());
    engine.respawn_kid();
    assert_eq!(sample(&mut engine, 70, 0, 0), (-1, 1, false));
    engine.levels.insert(4, flat_level());
    engine.select_level(4);
    assert_eq!(sample(&mut engine, 70, 0, 0), (-1, 1, false));
    engine.joystick.calibrate(5, 4);
    assert_eq!(sample(&mut engine, 5, 4, 0), (0, 0, false));
    assert_eq!(sample(&mut engine, 15, 19, 0), (1, 1, false));
}

#[test]
fn keyboard_selection_and_failed_centering_restore_keyboard_directions() {
    let mut engine = play(3, flat_level());
    for failure in [None, Some((128, 35)), Some((35, 128))] {
        assert!(engine.joystick.calibrate(35, 35));
        engine.joystick.flip_x();
        if let Some((x, y)) = failure {
            assert!(!engine.joystick.calibrate(x, y));
        } else {
            engine.joystick.select_keyboard();
        }
        assert_eq!(
            sample(&mut engine, 70, 70, Key::RIGHT | Key::UP | Key::ACTION),
            (1, -1, true)
        );
    }
}

#[test]
fn stick_motion_cannot_wake_escape_but_the_controller_is_sampled_on_single_step() {
    let mut engine = play(3, flat_level());
    engine.joystick.calibrate(35, 35);
    sample(&mut engine, 35, 35, Key::PAUSE);
    let time = engine.remaining_ticks;
    sample(&mut engine, 70, 35, Key::ACTION);
    assert!(engine.paused);
    assert_eq!(engine.remaining_ticks, time);
    assert_eq!(sample(&mut engine, 70, 35, Key::PAUSE), (1, 0, false));
    assert!(engine.paused);
    assert_eq!(engine.remaining_ticks, time - 1);
    assert_eq!(sample(&mut engine, 35, 0, Key::LEFT), (0, -1, false));
    assert!(!engine.paused);
}

#[test]
fn demo_ignores_motion_but_accepts_a_button_or_a_real_key_from_either_device() {
    for key in [Key::ACTION, Key::RIGHT, Key::KEY_PRESS] {
        let mut engine = play(1, flat_level());
        engine.levels.insert(0, flat_level());
        engine.joystick.calibrate(35, 35);
        engine.start_demo();
        for x in [0, 70, 0, 35] {
            sample(&mut engine, x, 70, 0);
            assert!(engine.demo.active);
        }
        sample(&mut engine, 0, 35, key);
        assert_eq!(engine.current_level(), 1);
        assert!(!engine.demo.active);
    }
}
