//! SPECIALK.S KEYS and DEMOKEYS run before the next gameplay frame.
mod common;

use common::{flat_level, play};
use pop_core::input::InputState as Key;
use pop_core::title::TitleScreen;
use pop_core::{Engine, INITIAL_TIMER_TICKS, ViewMode};

fn tick(engine: &mut Engine, mask: u16) {
    engine.set_input(mask);
    engine.tick();
}

fn demo(attract: bool) -> Engine {
    let mut engine = play(1, flat_level());
    engine.levels.insert(0, flat_level());
    if attract {
        engine.start_attract_mode();
        engine.title.screen = TitleScreen::TitleBrief;
        engine.title.finished = true;
        engine.tick();
    } else {
        engine.start_demo();
    }
    assert_eq!(engine.current_level(), 0);
    assert!(engine.demo.active);
    engine
}

#[test]
fn escape_freezes_the_display_and_simulation_until_the_next_press() {
    let mut engine = play(3, flat_level());
    // The featherfall warning alternates each frame, even on a synthetic level.
    engine.kid.weightless = 12;
    engine.tick();
    let pixels = engine.framebuffer().to_vec();
    let frame = engine.game.tick_count;
    let clock = engine.remaining_ticks;
    let banner = engine.level_banner_ticks;
    let next_random = engine.rng.clone().next_u8();
    for mask in [Key::PAUSE, Key::PAUSE, 0, 0, 0] {
        tick(&mut engine, mask);
        assert!(engine.paused);
        assert!(engine.framebuffer() == pixels);
        assert_eq!(engine.game.tick_count, frame);
        assert_eq!(engine.remaining_ticks, clock);
        assert_eq!(engine.level_banner_ticks, banner);
        assert_eq!(engine.rng.clone().next_u8(), next_random);
    }
    tick(&mut engine, Key::PAUSE);
    assert!(engine.framebuffer() != pixels);
    for mask in [Key::PAUSE, 0] {
        tick(&mut engine, mask);
        assert!(engine.paused);
        assert_eq!(engine.game.tick_count, frame + 1);
        assert_eq!(engine.remaining_ticks, clock - 1);
        assert_eq!(engine.level_banner_ticks, banner - 1);
    }
}

#[test]
fn distinct_escape_taps_on_consecutive_ticks_each_step_once_after_freezing() {
    let mut engine = play(3, flat_level());
    for steps in 0..=3 {
        tick(&mut engine, Key::PAUSE | Key::KEY_PRESS);
        assert!(engine.paused);
        assert_eq!(engine.remaining_ticks, INITIAL_TIMER_TICKS - steps);
    }
}

#[test]
fn direct_step_consumes_the_pending_key_without_replaying_it() {
    let mut engine = demo(false);
    engine.toggle_pause();
    engine.set_input(Key::KEY_PRESS | Key::RIGHT);
    engine.step_frame();
    assert_eq!(engine.demo.frame, 1);
    engine.tick();
    assert!(engine.paused && engine.demo.active);
    assert_eq!(engine.demo.frame, 1);
}

#[test]
fn the_wake_key_runs_one_frame_without_showing_time_or_restarting() {
    for key in [Key::SHOW_TIME, Key::RESTART, Key::KEY_PRESS] {
        let mut engine = play(3, flat_level());
        // Clear the opening notices so an unwanted time request is visible.
        for _ in 0..40 {
            engine.tick();
        }
        let clock = engine.remaining_ticks;
        engine.kid.hp = 2;
        tick(&mut engine, Key::PAUSE);
        tick(&mut engine, key);
        assert!(!engine.paused);
        assert_eq!(engine.remaining_ticks, clock - 1);
        assert_eq!(engine.kid.hp, 2);
        assert_eq!(engine.time_banner_ticks, 0);
        tick(&mut engine, 0);
        tick(&mut engine, Key::SHOW_TIME);
        assert!(engine.time_banner_ticks > 0);
    }
}

#[test]
fn a_direction_used_to_resume_moves_the_kid_only_if_still_held_next_frame() {
    let mut engine = play(3, flat_level());
    for _ in 0..10 {
        engine.tick();
    }
    let standing = (engine.kid.x, engine.kid.posn);
    tick(&mut engine, Key::PAUSE);
    tick(&mut engine, Key::RIGHT);
    assert!(!engine.paused);
    assert_eq!((engine.kid.x, engine.kid.posn), standing);
    tick(&mut engine, Key::RIGHT);
    assert_ne!((engine.kid.x, engine.kid.posn), standing);
}

#[test]
fn fresh_keys_and_the_action_button_start_level_one_from_either_demo() {
    for attract in [false, true] {
        for key in [
            Key::KEY_PRESS,
            Key::SHOW_TIME,
            Key::RESTART,
            Key::LEFT,
            Key::ACTION,
        ] {
            let mut engine = demo(attract);
            engine.remaining_ticks = 100;
            tick(&mut engine, key);
            assert_eq!(engine.view_mode, ViewMode::Play);
            assert_eq!(engine.current_level(), 1, "attract={attract}, key={key}");
            assert!(!engine.demo.active && !engine.attract_mode);
            assert_eq!(engine.remaining_ticks, INITIAL_TIMER_TICKS);
            assert_eq!(engine.time_banner_ticks, 0);
        }
    }
}

#[test]
fn a_direction_held_across_demo_entry_is_not_a_new_keypress() {
    let mut engine = play(3, flat_level());
    engine.levels.insert(0, flat_level());
    engine.levels.insert(1, flat_level());
    tick(&mut engine, Key::LEFT);
    engine.start_demo();
    tick(&mut engine, Key::LEFT);
    assert!(engine.demo.active);
    tick(&mut engine, Key::LEFT | Key::UP);
    assert_eq!(engine.current_level(), 1);
}

#[test]
fn stepping_and_resuming_the_demo_consume_the_keyboard_strobe() {
    let mut engine = demo(true);
    tick(&mut engine, Key::PAUSE);
    tick(&mut engine, 0);
    assert_eq!(engine.demo.frame, 0);
    tick(&mut engine, Key::PAUSE);
    assert!(engine.paused);
    assert_eq!(engine.demo.frame, 1);
    tick(&mut engine, Key::RIGHT);
    assert!(!engine.paused);
    tick(&mut engine, Key::RIGHT);
    assert!(engine.demo.active);
    assert_eq!(engine.demo.frame, 3);
    tick(&mut engine, 0);
    tick(&mut engine, Key::RIGHT);
    assert_eq!(engine.current_level(), 1);
}

#[test]
fn the_button_cannot_wake_the_keyboard_wait_but_is_sampled_when_it_ends() {
    for key in [Key::PAUSE, Key::KEY_PRESS] {
        let mut engine = demo(false);
        tick(&mut engine, Key::PAUSE);
        tick(&mut engine, Key::ACTION);
        assert!(engine.paused && engine.demo.active);
        assert_eq!(engine.demo.frame, 0);
        tick(&mut engine, key | Key::ACTION);
        assert_eq!(engine.current_level(), 1);
        assert!(!engine.paused);
    }
}
