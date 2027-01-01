//! MASTER.S title and victory paths, with synthetic levels and no audio device.
mod common;

use common::{flat_level, play};
use pop_core::audio::SoundId;
use pop_core::input::InputState as Key;
use pop_core::title::TitleScreen::*;
use pop_core::{Engine, ViewMode};

fn input(engine: &mut Engine, mask: u16) {
    engine.set_input(mask);
    engine.tick();
}

fn victory() -> Engine {
    let mut level = flat_level();
    level.kid_start_scrn = 5;
    let mut engine = play(14, level);
    engine.levels.insert(1, flat_level());
    engine.tick();
    assert!(engine.won);
    assert_eq!(engine.view_mode, ViewMode::PrincessCutscene);
    assert_eq!(engine.current_cutscene(), 7);
    engine.take_audio_events();
    engine
}

fn last_frame(engine: &mut Engine) {
    assert_eq!(engine.view_mode, ViewMode::TitleScreen);
    engine.title.frame = engine.title.duration - 1;
    engine.tick();
}

#[test]
fn victory_runs_the_epilogue_and_palace_before_the_curtain_and_blackout() {
    let mut engine = victory();
    let remaining = engine.remaining_ticks;
    for frame in 1..=74 {
        engine.tick();
        if frame == 32 {
            assert_eq!(engine.take_audio_events(), [SoundId::EmbraceMusic as u8]);
        }
    }
    // Without a playback notification the epilogue includes a reading interval.
    for (card, duration, cue) in [
        (Epilog, 156 + 5, Some(SoundId::EpilogueMusic)),
        (VictoryPalace, 23, None),
        (Curtain, 18, Some(SoundId::CurtainMusic)),
    ] {
        assert_eq!(engine.view_mode, ViewMode::TitleScreen);
        assert_eq!(engine.music_wait_cue(), cue);
        assert_eq!(engine.take_audio_events(), cue.map(|s| s as u8).as_slice());
        for frame in 0..duration {
            assert_eq!(engine.title.screen, card);
            assert_eq!(engine.title.frame, frame);
            assert!(engine.won && !engine.attract_mode);
            engine.tick();
        }
    }
    assert_eq!(engine.title.screen, Blackout);
    assert!(engine.take_audio_events().is_empty());
    assert_eq!(engine.music_wait_cue(), None);
    assert_eq!(engine.remaining_ticks, remaining);
}

#[test]
fn skipping_cut_seven_still_enters_the_uninterruptible_epilogue() {
    let mut engine = victory();
    input(&mut engine, Key::ACTION);
    assert_eq!(engine.title.screen, Epilog);
    assert_eq!(engine.music_wait_cue(), Some(SoundId::EpilogueMusic));
    engine.epilogue_playing();
    // After actual playback only the five-tick pauseNI(15) remains.
    for mask in [Key::RESTART, Key::PAUSE, Key::RIGHT, Key::KEY_PRESS] {
        input(&mut engine, mask);
        assert_eq!(engine.title.screen, Epilog);
        assert!(engine.won && !engine.paused);
    }
    input(&mut engine, Key::SHOW_TIME);
    assert_eq!(engine.title.screen, VictoryPalace);
    assert_eq!(engine.title_wipe_progress(), 0);
    for _ in 0..6 {
        input(&mut engine, Key::KEY_PRESS);
    }
    assert_eq!(engine.title_wipe_progress(), 255);
    assert_eq!(engine.title.screen, VictoryPalace);
    last_frame(&mut engine);
    input(&mut engine, Key::ACTION);
    assert_eq!(engine.title.screen, Curtain);
    assert_eq!(engine.title.frame, 1);
}

#[test]
fn blackout_waits_for_a_new_keyboard_press_and_consumes_it_before_the_intro() {
    let mut engine = victory();
    input(&mut engine, Key::ACTION);
    engine.set_input(0);
    last_frame(&mut engine);
    last_frame(&mut engine);
    engine.set_input(Key::LEFT);
    last_frame(&mut engine);
    assert_eq!(engine.title.screen, Blackout);
    assert!(engine.title_uses_framebuffer());
    assert!(
        engine
            .framebuffer()
            .chunks_exact(4)
            .all(|p| p == [0, 0, 0, 255])
    );
    let frame = engine.game.tick_count;
    for mask in [Key::LEFT, 0, Key::ACTION, 0] {
        input(&mut engine, mask);
        assert_eq!(engine.title.screen, Blackout);
    }
    for _ in 0..512 {
        engine.tick();
    }
    assert_eq!(engine.game.tick_count, frame);
    assert!(engine.won && !engine.attract_mode);
    input(&mut engine, Key::SHOW_TIME);
    assert!(engine.attract_mode && !engine.won);
    assert_eq!(engine.title.screen, MainBackground);
    engine.tick(); // still held
    assert_eq!(engine.view_mode, ViewMode::TitleScreen);
    input(&mut engine, 0);
    input(&mut engine, Key::SHOW_TIME);
    assert_eq!(engine.view_mode, ViewMode::Play);
    assert_eq!(engine.current_level(), 1);
}

#[test]
fn intro_restores_a_clean_splash_between_credits_then_goes_directly_to_the_demo() {
    let mut engine = play(1, flat_level());
    engine.levels.insert(0, flat_level());
    engine.take_audio_events();
    engine.start_attract_mode();
    // MASTER.S tpause delays, converted to 12 Hz for a silent host.
    for (card, ticks) in [
        (MainBackground, 17),
        (Presents, 30),
        (MainBackground, 16),
        (Author, 30),
        (MainBackground, 14),
        (MainTitle, 53),
        (Prolog1, 95),
    ] {
        assert_eq!((engine.title.screen, engine.title.duration), (card, ticks));
        assert_eq!(
            engine.title_wipe_progress(),
            if card == Prolog1 { 0 } else { 255 }
        );
        last_frame(&mut engine);
    }
    assert_eq!(engine.view_mode, ViewMode::PrincessCutscene);
    assert_eq!(engine.current_cutscene(), 0);
    let cues = engine.take_audio_events();
    assert_eq!(
        cues.iter()
            .filter(|&&c| c == SoundId::PrologueAMusic as u8)
            .count(),
        1
    );
    for _ in 0..218 {
        assert_eq!(engine.view_mode, ViewMode::PrincessCutscene);
        engine.tick();
    }
    for (card, ticks) in [(Prolog2, 95), (MainBackground, 8), (TitleBrief, 61)] {
        assert_eq!((engine.title.screen, engine.title.duration), (card, ticks));
        last_frame(&mut engine);
    }
    assert_eq!(engine.view_mode, ViewMode::Play);
    assert_eq!(engine.current_level(), 0);
    assert!(engine.attract_mode && engine.demo.active);
}

#[test]
fn escape_in_the_intro_freezes_and_releases_the_card_without_single_stepping() {
    let mut engine = play(1, flat_level());
    engine.start_attract_mode();
    engine.tick();
    let frame = engine.title.frame;
    for mask in [Key::PAUSE, Key::PAUSE, 0, Key::ACTION, 0] {
        input(&mut engine, mask);
        assert!(engine.paused);
        assert_eq!(engine.title.frame, frame);
    }
    input(&mut engine, Key::PAUSE);
    assert!(!engine.paused);
    assert_eq!(engine.title.frame, frame);
    input(&mut engine, 0);
    assert_eq!(engine.title.frame, frame + 1);
    input(&mut engine, Key::PAUSE);
    input(&mut engine, Key::KEY_PRESS);
    assert!(!engine.paused && !engine.attract_mode);
    assert_eq!(engine.view_mode, ViewMode::Play);
}

#[test]
fn ordinary_keys_directions_and_the_action_button_start_play_from_the_intro() {
    for key in [Key::KEY_PRESS, Key::LEFT, Key::RIGHT, Key::ACTION] {
        let mut engine = play(3, flat_level());
        engine.levels.insert(1, flat_level());
        engine.start_attract_mode();
        input(&mut engine, key);
        assert!(!engine.attract_mode);
        assert_eq!(engine.view_mode, ViewMode::Play);
        assert_eq!(engine.current_level(), 1);
    }
}

#[test]
fn browsing_the_extra_credits_and_epilogue_never_enters_the_victory_wait() {
    let mut engine = victory();
    engine.select_title_screen(TitleBrief as u8);
    assert!(!engine.won && !engine.attract_mode);
    input(&mut engine, Key::RIGHT);
    assert_eq!(engine.title.screen, Credits);
    input(&mut engine, 0);
    input(&mut engine, Key::RIGHT);
    assert_eq!(engine.title.screen, Epilog);
    assert_eq!(engine.music_wait_cue(), None);
    let duration = engine.title.duration;
    engine.epilogue_playing();
    assert_eq!(engine.title.duration, duration);
    last_frame(&mut engine);
    assert_eq!(engine.title.screen, MainBackground);
    input(&mut engine, Key::LEFT);
    assert_eq!(engine.title.screen, Epilog);
    assert_eq!(engine.view_mode, ViewMode::TitleScreen);
}
