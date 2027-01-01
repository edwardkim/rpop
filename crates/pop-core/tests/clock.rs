//! SPECIALK.S KEEPTIME runs after the characters, before TOPCTRL.S DispMsg.
mod common;

use common::{flat_level, play};
use pop_core::input::InputState;
use pop_core::objects::FallingFloor;
use pop_core::{INITIAL_TIMER_TICKS, ViewMode};

#[test]
fn first_notice_waits_for_the_level_banner_and_is_not_repeated_on_retry() {
    let mut engine = play(3, flat_level());
    for tick in 0..20 {
        assert_eq!(engine.level_banner_ticks, 20 - tick);
        assert_eq!(engine.time_banner_ticks, 0);
        assert_eq!(engine.next_time_msg, 0);
        engine.tick();
    }
    assert_eq!(engine.time_banner_ticks, 20);
    assert_eq!(engine.next_time_msg, 2);
    engine.respawn_kid();
    for _ in 0..20 {
        engine.tick();
    }
    assert_eq!(engine.time_banner_ticks, 0);
    let saved = engine.export_save_state().unwrap();
    assert!(engine.import_save_state(&saved));
    for _ in 0..20 {
        engine.tick();
    }
    assert_eq!(engine.time_banner_ticks, 20);
    assert_eq!(engine.next_time_msg, 2);
}

#[test]
fn a_manual_request_delays_the_scheduled_one_without_skipping_it() {
    let mut engine = play(3, flat_level());
    engine.remaining_ticks = INITIAL_TIMER_TICKS - 3600;
    engine.next_time_msg = 2;
    // Space is queued behind the level banner.
    engine.set_input(InputState::SHOW_TIME);
    engine.tick();
    engine.set_input(0);
    for _ in 1..25 {
        engine.tick();
    }
    assert_eq!(engine.remaining_ticks, INITIAL_TIMER_TICKS - 3625);
    assert_eq!(engine.next_time_msg, 2);
    assert_eq!(engine.time_banner_ticks, 15);
    for _ in 0..15 {
        engine.tick();
    }
    assert_eq!(engine.next_time_msg, 4);
    assert_eq!(engine.time_banner_ticks, 20);
}

#[test]
fn requesting_time_can_reveal_zero_before_the_scheduled_timeout() {
    // At 43500 GETMINLEFT still has one minute and zero seconds.
    // At 43501 both are zero, even though the automatic check is at 43505.
    for (frame, lost) in [(43_500, false), (43_501, true)] {
        let mut engine = play(3, flat_level());
        engine.remaining_ticks = INITIAL_TIMER_TICKS - frame + 1;
        engine.next_time_msg = 32;
        engine.show_time_banner();
        engine.tick();
        assert_eq!(engine.time_up, lost);
        assert_eq!(engine.remaining_ticks, INITIAL_TIMER_TICKS - frame);
    }
}

#[test]
fn the_last_minute_continues_across_the_direct_tower_transition() {
    let mut bp = flat_level();
    bp.kid_start_scrn = 23;
    let mut engine = play(12, bp);
    engine.levels.insert(13, flat_level());
    engine.remaining_ticks = INITIAL_TIMER_TICKS - 42_776;
    engine.next_time_msg = 32;
    engine.show_time_banner();
    engine.tick();
    assert_eq!(engine.current_level(), 13);
    assert_eq!(engine.remaining_ticks, INITIAL_TIMER_TICKS - 42_776);
    engine.tick();
    assert_eq!(engine.time_banner_ticks, 1);
    assert_eq!(engine.remaining_seconds(), 60);
}

#[test]
fn the_last_minute_counts_down_to_two_and_timeout_waits_five_more_frames() {
    let mut engine = play(3, flat_level());
    for (elapsed, next) in [(42_775, 30), (43_482, 32)] {
        engine.remaining_ticks = INITIAL_TIMER_TICKS - elapsed;
        engine.next_time_msg = next;
        engine.level_banner_ticks = 0;
        engine.tick();
        assert_eq!(engine.next_time_msg, 32);
        assert_eq!(engine.remaining_seconds(), if next == 30 { 60 } else { 2 });
        assert_eq!(engine.time_banner_ticks, 1);
    }
    for frame in 43_484..=43_504 {
        engine.tick();
        assert_eq!(engine.remaining_seconds(), u32::from(frame <= 43_495));
        assert_eq!(engine.time_banner_ticks, 0);
        assert!(!engine.time_up, "frame {frame}");
    }
    engine.tick();
    assert_eq!((engine.remaining_ticks, engine.next_time_msg), (0, 34));
    assert!(engine.time_up);
    assert_eq!(engine.view_mode, ViewMode::PrincessCutscene);
}

#[test]
fn a_fatal_slab_on_the_last_frame_stops_the_clock_before_expiry() {
    let mut engine = play(3, flat_level());
    engine.remaining_ticks = 1;
    engine.kid.hp = 1;
    engine.mover.mobs.push(FallingFloor {
        room: 1,
        x_col: engine.kid.block_x as u8 * 4,
        y: engine.kid.y - 20,
        row: 0,
        vel: 1,
    });
    engine.tick();
    assert!(!engine.kid.alive && !engine.time_up);
    assert_eq!(engine.remaining_ticks, 1);
}

#[test]
fn demo_victory_and_pause_do_not_advance_the_clock() {
    for level in [0, 14] {
        let mut engine = play(level, flat_level());
        engine.tick();
        assert_eq!(engine.remaining_ticks, INITIAL_TIMER_TICKS);
        assert_eq!(engine.next_time_msg, 0);
    }
    let mut engine = play(3, flat_level());
    engine.toggle_pause();
    engine.tick();
    assert_eq!(engine.remaining_ticks, INITIAL_TIMER_TICKS);
    engine.step_frame();
    assert_eq!(engine.remaining_ticks, INITIAL_TIMER_TICKS - 1);
}
