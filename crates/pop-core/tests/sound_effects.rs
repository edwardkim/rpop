//! SPECIALK.S ADDSOUND and SOUND.S PLAYBACK, using synthetic rooms.
mod common;

use pop_core::audio::{AudioQueue, SoundId::*};
use pop_core::objects::Trob;
use pop_core::render::bgdata::{EXIT, PRESSPLATE};
use pop_core::{Engine, ViewMode};

#[test]
fn the_first_32_effects_survive_in_reverse_order_including_repeats() {
    let mut audio = AudioQueue::new();
    audio.push(BumpWall);
    for _ in 0..30 {
        audio.push(Footstep);
    }
    audio.push(PlateDown);
    audio.push(SwordClash);
    let events = audio.drain_bytes();
    assert_eq!(events.len(), 32);
    assert_eq!(events[0], PlateDown as u8);
    assert_eq!(events[1..31], [Footstep as u8; 30]);
    assert_eq!(events[31], BumpWall as u8);
    assert!(audio.drain_bytes().is_empty());
    audio.push(PlateUp);
    assert_eq!(audio.drain_bytes(), [PlateUp as u8]);
}

#[test]
fn the_cutscene_door_and_title_cues_bypass_a_full_effects_table() {
    let mut audio = AudioQueue::new();
    for _ in 0..32 {
        audio.push(Footstep);
    }
    audio.push(PrincessDoorOpen);
    audio.push(PrologueBMusic);
    let events = audio.drain_bytes();
    assert_eq!(events[..32], [Footstep as u8; 32]);
    assert_eq!(events[32..], [PrincessDoorOpen as u8, PrologueBMusic as u8]);
}

fn rising_exit(state: u8) -> Engine {
    let mut bp = common::flat_level();
    bp.set_tile(2, 0, EXIT, state);
    bp.set_tile(2, 8, PRESSPLATE, 0);
    let mut engine = common::play(3, bp);
    engine.select_room(2);
    for loc in [0, 8] {
        engine.mover.trobs.push(Trob {
            room: 2,
            loc,
            dir: 1,
        });
    }
    engine
}

#[test]
fn frames_stay_chronological_and_the_exit_song_follows_the_last_effect() {
    let mut engine = rising_exit(164);
    engine.tick();
    engine.tick();
    // ANIMTRANS visits the plate first. On frame two MOVER.S:783–802
    // registers RaisingExit, then GateDown and finally cues the song.
    assert_eq!(
        engine.take_audio_events(),
        [RaisingExit, PlateUp, GateDown, RaisingExit, ExitOpenMusic].map(|s| s as u8)
    );
    assert_eq!(engine.music_wait_cue(), Some(ExitOpenMusic));
    assert!(engine.take_audio_events().is_empty());
}

#[test]
fn the_limit_resets_each_tick_even_when_the_host_has_not_drained() {
    let mut engine = rising_exit(164);
    for _ in 0..32 {
        engine.audio.push(SwordClash);
    }
    engine.tick();
    for _ in 0..32 {
        engine.audio.push(Footstep);
    }
    engine.tick();
    let events = engine.take_audio_events();
    assert_eq!(events[..32], [SwordClash as u8; 32]);
    assert_eq!(events[32..64], [Footstep as u8; 32]);
    assert_eq!(events[64..], [ExitOpenMusic as u8]);
}

#[test]
fn restart_and_timeout_discard_only_the_interrupted_frame() {
    for timeout in [false, true] {
        let mut engine = rising_exit(164);
        engine.tick();
        if timeout {
            engine.remaining_ticks = 1;
            engine.tick();
            assert_eq!(engine.view_mode, ViewMode::PrincessCutscene);
        } else {
            engine.audio.push(BumpWall);
            engine.respawn_kid();
        }
        assert_eq!(
            engine.take_audio_events(),
            [RaisingExit as u8, PlateUp as u8]
        );
    }
}
