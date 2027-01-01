//! Timer and death transitions on a flat, synthetic level.
mod common;

use pop_core::anim::seqtable::{SEQ_HALVE, SEQ_IMPALE, SEQ_STABKILL};
use pop_core::audio::SoundId;
use pop_core::input::InputState;
use pop_core::objects::FallingFloor;
use pop_core::{Engine, ViewMode};

fn play(level: u8, ticks: u32) -> Engine {
    let mut engine = common::play(level, common::flat_level());
    engine.remaining_ticks = ticks;
    engine
}

fn die(engine: &mut Engine, seq: u8) {
    engine.kid.alive = false;
    engine.kid.hp = 0;
    engine.kid.jump_seq(seq);
    engine.kid.anim_char(&mut engine.audio);
}

#[test]
fn last_chance_ends_automatically_after_the_final_death_pose() {
    for (seq, pose) in [(SEQ_IMPALE, 177), (SEQ_HALVE, 178), (SEQ_STABKILL, 185)] {
        let mut engine = play(13, 0);
        die(&mut engine, seq);
        for _ in 0..30 {
            if engine.kid.posn == pose {
                break;
            }
            engine.tick();
            assert_eq!(engine.music_wait_cue(), None);
            assert_eq!(engine.view_mode, ViewMode::Play);
        }
        assert_eq!(engine.kid.posn, pose);
        // TOPCTRL.S:1106–1130 counts four settled frames and checks the
        // song before deciding whether to offer a retry or go to YouLose.
        engine.tick();
        assert_eq!(engine.music_wait_cue(), Some(SoundId::DeathTune));
        let frame = engine.game.tick_count;
        for _ in 0..25 {
            engine.tick_music();
        }
        assert_eq!(engine.game.tick_count, frame);
        for _ in 2..=4 {
            engine.tick();
            assert_eq!(engine.music_wait_cue(), None);
            assert!(!engine.continue_visible());
        }
        assert_eq!(engine.view_mode, ViewMode::Play);
        engine.tick();
        assert!(engine.time_up && !engine.won);
        assert_eq!(engine.view_mode, ViewMode::PrincessCutscene);
        assert_eq!(engine.current_cutscene(), 6);
        assert!(engine.cutscene.auto_return);
        let events = engine.take_audio_events();
        assert!(!events.contains(&(SoundId::FlashMsg as u8)));
    }
}

#[test]
fn lethal_falling_floor_on_last_attempt_returns_to_the_intro_without_input() {
    let mut engine = play(13, 0);
    engine.kid.hp = 1;
    engine.mover.mobs.push(FallingFloor {
        room: engine.kid.room,
        x_col: engine.kid.block_x as u8 * 4,
        y: engine.kid.y - 20,
        vel: 1,
        row: engine.kid.block_y as u8,
    });
    engine.tick();
    assert!(!engine.kid.alive && !engine.time_up);
    for _ in 0..30 {
        engine.tick();
        if engine.time_up {
            break;
        }
    }
    assert!(engine.time_up && engine.current_cutscene() == 6);
    for _ in 0..102 {
        assert_eq!(engine.view_mode, ViewMode::PrincessCutscene);
        engine.tick();
    }
    assert_eq!(engine.view_mode, ViewMode::TitleScreen);
    assert!(engine.attract_mode);
}

#[test]
fn zero_time_grants_a_live_vizier_fight_but_no_retry_after_death() {
    let mut engine = play(13, 1);
    for _ in 0..24 {
        engine.tick();
    }
    assert_eq!(engine.remaining_ticks, 0);
    assert!(engine.kid.alive && !engine.time_up);
    assert_eq!(engine.view_mode, ViewMode::Play);
    die(&mut engine, SEQ_IMPALE);
    engine.set_input(InputState::RESTART);
    engine.tick();
    assert!(!engine.kid.alive);
    engine.respawn_kid(); // Web restart button and Ctrl+A.
    assert!(!engine.kid.alive);
    engine.set_input(InputState::ACTION);
    for _ in 0..20 {
        engine.tick();
    }
    assert!(engine.time_up && !engine.kid.alive);
    assert_eq!(engine.current_cutscene(), 6);
}

#[test]
fn a_death_with_time_left_still_allows_continue() {
    let mut engine = play(13, 2);
    die(&mut engine, SEQ_IMPALE);
    for _ in 0..24 {
        engine.tick();
    }
    assert_eq!(engine.remaining_ticks, 2);
    assert!(!engine.kid.alive && !engine.time_up);
    engine.set_input(InputState::ACTION);
    engine.tick();
    assert!(engine.kid.alive && !engine.time_up);
    assert_eq!(engine.current_level(), 13);
    assert_eq!(engine.view_mode, ViewMode::Play);
}

#[test]
fn an_earlier_level_has_no_last_chance() {
    let mut engine = play(12, 0);
    engine.tick();
    assert!(engine.time_up);
    assert_eq!(engine.view_mode, ViewMode::PrincessCutscene);
    assert_eq!(engine.current_cutscene(), 6);
}

#[test]
fn loading_a_live_saved_game_does_not_inherit_the_previous_death() {
    let mut engine = play(13, 0);
    let saved = engine.export_save_state().unwrap();
    die(&mut engine, SEQ_IMPALE);
    engine.tick();
    assert!(engine.import_save_state(&saved));
    engine.tick();
    assert!(engine.kid.alive && !engine.time_up);
    assert_eq!(engine.view_mode, ViewMode::Play);
}

#[test]
fn last_chance_death_cannot_loop_the_running_animation_forever() {
    let mut engine = play(13, 0);
    engine.kid.alive = false;
    engine.kid.hp = 0;
    for _ in 0..40 {
        engine.tick();
        if engine.time_up {
            break;
        }
    }
    assert!(engine.time_up);
    assert_eq!(engine.current_cutscene(), 6);
}
