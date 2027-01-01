//! TOPCTRL.S CtrlPlayer, SongCues and DispMsg with a stopped death pose.
mod common;

use common::{flat_level, play};
use pop_core::anim::seqtable::{SEQ_FREEFALL, SEQ_HALVE, SEQ_HARDLAND, SEQ_IMPALE, SEQ_STABKILL};
use pop_core::audio::SoundId;
use pop_core::input::InputState;
use pop_core::objects::FallingFloor;
use pop_core::render::bgdata::TORCH;
use pop_core::{Engine, ViewMode};

fn dead_kid(sequence: u8) -> Engine {
    let mut engine = play(2, flat_level());
    engine.kid.alive = false;
    engine.kid.hp = 0;
    engine.kid.jump_seq(sequence);
    engine.kid.anim_char(&mut engine.audio);
    engine.take_audio_events();
    engine
}

fn stopped_kid() -> Engine {
    let engine = dead_kid(SEQ_HARDLAND);
    assert_eq!(engine.kid.posn, 185);
    engine
}

fn has_event(engine: &mut Engine, sound: SoundId) -> bool {
    engine.take_audio_events().contains(&(sound as u8))
}

#[test]
fn an_idle_death_flashes_ten_times_then_returns_to_the_title() {
    let mut engine = stopped_kid();
    let remaining = engine.remaining_ticks;
    let mut flashes = Vec::new();
    for tick in 1..=258 {
        engine.tick();
        assert_eq!(engine.view_mode, ViewMode::Play, "tick {tick}");
        assert_eq!(engine.remaining_ticks, remaining);
        let visible = match tick {
            5..=164 => true,
            169..=243 => (tick - 169) % 8 < 3,
            _ => false,
        };
        assert_eq!(engine.continue_visible(), visible, "tick {tick}");
        if has_event(&mut engine, SoundId::FlashMsg) {
            flashes.push(tick);
        }
    }
    assert_eq!(flashes, [169, 177, 185, 193, 201, 209, 217, 225, 233, 241]);
    engine.tick();
    assert_eq!(engine.view_mode, ViewMode::TitleScreen);
    assert!(engine.attract_mode && !engine.time_up && !engine.won);
    assert!(!engine.continue_visible());
}

#[test]
fn a_held_button_restarts_on_the_fifth_still_tick() {
    let mut engine = stopped_kid();
    engine.set_input(InputState::ACTION);
    for _ in 0..4 {
        engine.tick();
        assert!(!engine.kid.alive);
    }
    engine.tick();
    assert!(engine.kid.alive);
    assert!(!engine.continue_visible());
    assert_eq!(engine.current_level(), 2);
    assert_eq!(engine.view_mode, ViewMode::Play);
}

#[test]
fn the_button_works_while_hidden_but_the_expiry_check_has_priority() {
    for (ticks, restart) in [(257, true), (258, false)] {
        let mut engine = stopped_kid();
        engine.set_input(InputState::RIGHT);
        for _ in 0..ticks {
            engine.tick();
        }
        assert!(!engine.kid.alive);
        assert!(!engine.continue_visible());
        engine.set_input(InputState::ACTION);
        engine.tick();
        assert_eq!(engine.kid.alive, restart, "after {ticks} ticks");
        assert_eq!(engine.attract_mode, !restart);
    }
}

#[test]
fn no_prompt_or_cue_until_the_death_animation_has_settled() {
    for (sequence, final_pose) in [(SEQ_IMPALE, 177), (SEQ_HALVE, 178), (SEQ_STABKILL, 185)] {
        let mut engine = dead_kid(sequence);
        engine.kid.heroic = true;
        for _ in 0..30 {
            // CtrlPlayer sees the previous frame before AnimChar runs.
            let settled = engine.kid.posn == final_pose;
            engine.tick();
            assert!(!engine.continue_visible());
            let cue = has_event(&mut engine, SoundId::HeroicDeathMusic);
            if settled {
                assert!(cue);
                break;
            }
            assert!(!cue);
        }
        assert_eq!(engine.kid.posn, final_pose);
        for still_tick in 2..=5 {
            engine.tick();
            assert_eq!(engine.continue_visible(), still_tick == 5);
            assert!(!has_event(&mut engine, SoundId::HeroicDeathMusic));
        }
    }
}

#[test]
fn pending_and_playing_cues_hold_the_prompt_and_restart_button() {
    let mut engine = stopped_kid();
    engine.active_bp.as_mut().unwrap().set_tile(1, 3, TORCH, 0);
    engine.mover.mobs.push(FallingFloor {
        room: 2,
        row: 0,
        x_col: 4,
        y: 0,
        vel: -40,
    });
    engine.set_input(InputState::ACTION);
    for _ in 0..10 {
        engine.tick();
        assert!(!engine.kid.alive && !engine.continue_visible());
        assert!(!has_event(&mut engine, SoundId::DeathTune));
    }
    engine.mover.mobs.clear();
    engine.tick();
    assert!(has_event(&mut engine, SoundId::DeathTune));
    assert!(!engine.kid.alive && !engine.continue_visible());
    let mut rng = engine.rng.clone();
    let clock = engine.game.tick_count;
    for _ in 0..30 {
        engine.tick_music();
        rng.next_u8();
    }
    assert_eq!(engine.game.tick_count, clock);
    assert_eq!(engine.rng.next_u8(), rng.next_u8());
    assert!(!engine.kid.alive && !engine.continue_visible());
    engine.tick();
    assert!(engine.kid.alive);
}

#[test]
fn pausing_freezes_the_prompt_and_restarting_resets_its_timer() {
    let mut engine = stopped_kid();
    for _ in 0..4 {
        engine.tick();
    }
    engine.toggle_pause();
    for _ in 0..8 {
        engine.tick();
        assert!(!engine.continue_visible());
    }
    engine.step_frame();
    assert!(engine.continue_visible());
    engine.respawn_kid();
    assert!(engine.kid.alive && !engine.continue_visible());
    engine.kid.alive = false;
    engine.kid.hp = 0;
    engine.kid.jump_seq(SEQ_HARDLAND);
    for _ in 0..6 {
        engine.tick();
    }
    assert!(engine.continue_visible());
    engine.select_room(2);
    engine.kid.alive = false;
    engine.kid.hp = 0;
    engine.kid.jump_seq(SEQ_HARDLAND);
    engine.tick();
    assert!(!engine.continue_visible());
}

#[test]
fn a_dead_runner_or_a_fall_beyond_the_screen_cannot_delay_the_prompt_forever() {
    for level in [2, 13] {
        let mut engine = play(level, flat_level());
        if level == 2 {
            // Fall below the last row with no neighboring room. No visible
            // landing can signal the start of CtrlPlayer's delay.
            engine.kid.jump_seq(SEQ_FREEFALL);
            engine.kid.anim_char(&mut engine.audio);
            engine.kid.y = 225;
            engine.kid.block_y = 3;
            engine.kid.vel_y = 30;
            engine.tick();
            assert!(engine.kid.y > pop_core::physics::SCRN_BOTTOM);
            assert!(!engine.kid.alive);
        } else {
            // Level 13 starts in a loop with no built-in death transition.
            engine.kid.alive = false;
            engine.kid.hp = 0;
        }
        for _ in 0..36 {
            engine.tick();
            if engine.continue_visible() {
                break;
            }
        }
        assert!(engine.continue_visible(), "level {level}");
    }
}
