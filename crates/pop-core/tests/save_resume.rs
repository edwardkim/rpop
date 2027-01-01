//! TOPCTRL.S RESTART keeps the milestone. STARTRESUME runs initgame first.
mod common;

use common::{flat_level, play};
use pop_core::audio::SoundId;
use pop_core::input::InputState;
use pop_core::render::bgdata::{EXIT, LOOSE, SPACE};
use pop_core::{Engine, INITIAL_TIMER_TICKS, ViewMode};

fn level_three() -> Engine {
    let mut bp = flat_level();
    bp.kid_start_scrn = 9;
    bp.kid_start_block = 24;
    bp.set_tile(7, 4, LOOSE, 0);
    bp.set_tile(2, 1, EXIT, 172);
    play(3, bp)
}

#[test]
fn a_save_keeps_starting_strength_and_time_but_the_milestone_is_for_retries_only() {
    let mut engine = level_three();
    engine.level3_milestone = true;
    engine.orig_strength = 5;
    engine.kid.max_hp = 6;
    engine.kid.hp = 1;
    for _ in 0..60 {
        engine.tick();
    }
    let saved = engine.export_save_state().unwrap();
    assert!(engine.level3_milestone);
    engine.respawn_kid();
    assert_eq!(engine.kid.room, 2);
    assert_eq!(
        engine.active_bp.as_ref().unwrap().tile(7, 4),
        Some((SPACE, 0))
    );
    assert_eq!(engine.export_save_state().unwrap(), saved);

    engine.toggle_pause();
    assert!(engine.import_save_state(&saved));
    assert!(!engine.paused && !engine.level3_milestone);
    assert_eq!(engine.view_mode, ViewMode::Play);
    assert_eq!(engine.kid.room, 9);
    assert_eq!(
        engine.active_bp.as_ref().unwrap().tile(7, 4),
        Some((LOOSE, 0))
    );
    assert_eq!((engine.kid.hp, engine.kid.max_hp), (5, 5));
    assert_eq!(engine.remaining_ticks, INITIAL_TIMER_TICKS - 60);
    assert_eq!(saved, "v2,3,5,60,2");
    assert_eq!(engine.export_save_state().unwrap(), saved);
}

#[test]
fn a_pending_time_notice_survives_a_save_at_the_same_frame_as_an_issued_one() {
    // The 55-minute notice can still be pending while a banner occupies the HUD.
    for next in [2, 4] {
        let mut engine = level_three();
        let saved = format!("v2,3,5,3625,{next}");
        assert!(engine.import_save_state(&saved));
        assert_eq!(engine.export_save_state().unwrap(), saved);
        assert_eq!(engine.remaining_ticks, INITIAL_TIMER_TICKS - 3625);
        let mut shown = false;
        for _ in 0..60 {
            engine.tick();
            shown |= engine.time_banner_ticks > 0;
        }
        // ResumeGame also requests the time if this notice was already issued.
        assert!(shown, "resume with NextTimeMsg={next}");
        assert_eq!(engine.export_save_state().unwrap(), "v2,3,5,3685,4");
    }
}

#[test]
fn old_browser_saves_convert_the_clock_and_discard_the_checkpoint_bit() {
    let mut engine = level_three();
    for (old, elapsed, next) in [
        (43_200, 0, 0),
        (12_984, 30_426, 18),
        (360, 43_137, 32),
        (0, 43_505, 34),
    ] {
        for bit in [0, 1] {
            engine.level3_milestone = true;
            assert!(engine.import_save_state(&format!("3,6,{old},{bit}")));
            assert!(!engine.level3_milestone);
            assert_eq!(engine.kid.room, 9);
            assert_eq!(engine.remaining_ticks, INITIAL_TIMER_TICKS - elapsed);
            assert_eq!(
                engine.export_save_state().unwrap(),
                format!("v2,3,6,{elapsed},{next}")
            );
        }
    }
}

#[test]
fn the_last_chance_preserves_even_a_saturated_elapsed_counter() {
    let mut engine = play(13, flat_level());
    let saved = "v2,13,4,65535,36";
    assert!(engine.import_save_state(saved));
    engine.tick();
    assert_eq!(engine.remaining_ticks, 0);
    assert!(engine.kid.alive && !engine.time_up);
    assert_eq!(engine.export_save_state().unwrap(), saved);
}

#[test]
fn legacy_early_levels_can_be_read_but_only_side_b_can_be_saved() {
    let mut engine = level_three();
    for level in [1, 2] {
        engine.levels.insert(level, flat_level());
        assert!(engine.import_save_state(&format!("{level},4,720,1")));
        assert_eq!(engine.current_level(), level);
        assert!(!engine.level3_milestone);
        engine.take_audio_events();
        assert!(engine.export_save_state().is_none());
        assert_eq!(engine.take_audio_events(), [SoundId::Splat as u8]);
    }
}

#[test]
fn invalid_saves_leave_the_current_game_untouched() {
    let mut engine = level_three();
    engine.levels.insert(2, flat_level());
    engine.level3_milestone = true;
    engine.respawn_kid();
    engine.toggle_pause();
    let before = engine.export_save_state().unwrap();
    for bad in [
        "v2,3,5,100",
        "v2,3,5,100,2,1",
        "v2,3,5,100,3", // not a word offset
        "v2,3,5,100,38",
        "v2,3,5,65536,2",
        "v2,3,11,100,2",
        "v2,2,5,100,2",
        "v2,4,5,100,2", // level not loaded
        "v3,3,5,100,2",
        "3,5,500,?",
    ] {
        assert!(!engine.import_save_state(bad), "{bad}");
        assert!(engine.paused && engine.level3_milestone);
        assert_eq!(engine.kid.room, 2);
        assert_eq!(engine.export_save_state().unwrap(), before);
    }
}

#[test]
fn reaching_the_next_level_clears_the_milestone_and_saves_the_new_strength() {
    let mut engine = level_three();
    engine.levels.insert(4, flat_level());
    engine.level3_milestone = true;
    engine.kid.max_hp = 6;
    engine.select_room(2);
    engine.set_input(InputState::UP);
    for _ in 0..64 {
        engine.tick();
        if engine.current_level() == 4 {
            break;
        }
    }
    assert_eq!(engine.current_level(), 4);
    assert_eq!(engine.orig_strength, 6);
    assert!(!engine.level3_milestone);
}
