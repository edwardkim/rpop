//! Level 13 entry, delayed cue and alert stance (AUTO.S and TOPCTRL.S).
mod common;

use common::{flat_level, play};
use pop_core::Engine;
use pop_core::anim::seqtable::{SEQ_STAND, SEQ_STARTRUN};
use pop_core::audio::SoundId;
use pop_core::game::character::Direction::{Left, Right};
use pop_core::objects::{FallingFloor, Trob};
use pop_core::render::bgdata::{GATE, LOOSE, SLICER, SPIKES, TORCH};

fn doorway(level: u8, from: u8) -> Engine {
    let mut bp = flat_level();
    bp.kid_start_scrn = from;
    bp.room_links[usize::from(from - 1)].right = 1;
    bp.room_links[0].left = from;
    bp.gd_start_block[0] = 7;
    bp.gd_start_face[0] = 0xff;
    let mut engine = play(level, bp);
    engine.kid.has_sword = false;
    engine.kid.x = 210;
    engine.kid.face = Right;
    engine.kid.jump_seq(SEQ_STAND);
    engine.kid.anim_char(&mut engine.audio);
    engine.kid.reread_blocks();
    engine.take_audio_events();
    engine
}

fn cues(engine: &mut Engine) -> usize {
    engine
        .take_audio_events()
        .iter()
        .filter(|&&id| id == SoundId::JaffarMusic as u8)
        .count()
}

fn with_falling_floor() -> Engine {
    let mut engine = doorway(13, 3);
    // A slab in another room still counts towards nummob.
    engine.mover.mobs.push(FallingFloor {
        room: 2,
        row: 0,
        x_col: 4,
        y: 0,
        vel: -40,
    });
    engine
}

#[test]
fn standing_still_starts_the_intro_on_the_cut_and_allows_engagement_next_tick() {
    let mut engine = doorway(13, 3);
    engine.tick();
    assert_eq!((engine.kid.room, engine.guard.room), (1, 1));
    assert_eq!(
        (engine.kid.posn, engine.guard.posn, engine.guard.sword),
        (15, 166, 0)
    );
    assert_eq!(cues(&mut engine), 1);
    engine.tick();
    assert_eq!(engine.guard.sword, 2);
    assert_eq!(cues(&mut engine), 0);
}

#[test]
fn only_the_right_cut_from_room_three_before_victory_queues_the_intro() {
    for (level, from, open) in [(12, 3, false), (13, 2, false), (13, 3, true)] {
        let mut engine = doorway(level, from);
        engine.mover.exit_open = open;
        engine.tick();
        assert_eq!(engine.kid.room, 1);
        engine.tick();
        assert_eq!(cues(&mut engine), 0);
        if level == 13 {
            assert_eq!(engine.guard.sword, 2);
        }
    }
    let mut engine = doorway(13, 3);
    engine.active_bp.as_mut().unwrap().room_links[2].left = 1;
    engine.kid.x = 48;
    engine.kid.face = Left;
    engine.tick();
    assert_eq!(engine.kid.room, 1);
    assert_eq!(cues(&mut engine), 0);
}

#[test]
fn a_running_kid_delays_the_intro_and_only_the_viziers_sword_draw() {
    let mut engine = doorway(13, 3);
    engine.kid.jump_seq(SEQ_STARTRUN);
    engine.tick();
    assert_eq!(engine.kid.room, 1);
    assert_eq!(cues(&mut engine), 0);
    engine.guard.face = Right;
    engine.guard.alert_heard = true;
    engine.tick();
    assert_eq!(engine.guard.face, Left);
    assert_eq!(engine.guard.sword, 0);
    engine.tick();
    assert_eq!(engine.guard.sword, 0);
    assert_eq!(cues(&mut engine), 0);
    engine.kid.jump_seq(SEQ_STAND);
    engine.tick();
    assert_eq!(engine.guard.sword, 0);
    assert_eq!(cues(&mut engine), 1);
    engine.tick();
    assert_eq!(engine.guard.sword, 2);
}

#[test]
fn twenty_five_attempts_include_the_cut_and_expire_after_the_last_ai_check() {
    for wait in [24, 25] {
        let mut engine = with_falling_floor();
        for tick in 0..wait {
            engine.tick();
            assert_eq!(engine.guard.sword, 0, "tick {tick}");
            assert_eq!(cues(&mut engine), 0);
        }
        engine.mover.mobs.clear();
        engine.tick();
        assert_eq!(engine.guard.sword, 0);
        assert_eq!(cues(&mut engine), usize::from(wait == 24));
        engine.tick();
        assert_eq!(engine.guard.sword, 2);
        assert_eq!(cues(&mut engine), 0);
    }
}

#[test]
fn only_fast_redraws_block_the_cue_including_a_final_spike_retraction() {
    for (tile, spec, ready) in [
        (GATE, 0, true),
        (LOOSE, 0xf1, true), // level 13 countdown before shaking
        (LOOSE, 0, false),
        (SPIKES, 0x86, true),
        (SPIKES, 0x81, false),
        (SPIKES, 9, false), // removed from the active list this tick
        (SLICER, 4, false),
        (SLICER, 5, true),
    ] {
        let mut engine = doorway(13, 3);
        engine
            .active_bp
            .as_mut()
            .unwrap()
            .set_tile(3, 11, tile, spec);
        engine.mover.trobs.push(Trob {
            room: 3,
            loc: 11,
            dir: 1,
        });
        engine.tick();
        assert_eq!(
            cues(&mut engine),
            usize::from(ready),
            "tile {tile} at {spec}"
        );
        if !ready {
            engine.mover.trobs.clear();
            engine.tick();
            assert_eq!(engine.guard.sword, 0);
            assert_eq!(cues(&mut engine), 1);
        }
    }
}

#[test]
fn restart_or_defeat_cancels_a_pending_intro() {
    for defeat in [false, true] {
        let mut engine = with_falling_floor();
        engine.tick();
        if defeat {
            engine.guard.kill(13, &mut engine.audio);
            engine.mover.mobs.clear();
        } else {
            engine.respawn_kid();
            engine.select_room(1);
            engine.kid.has_sword = false;
        }
        engine.tick();
        assert_eq!(cues(&mut engine), 0);
        assert_eq!(engine.mover.exit_open, defeat);
        if !defeat {
            assert_eq!(engine.guard.sword, 2);
        }
    }
}

#[test]
fn playback_advances_one_flame_at_a_time_without_advancing_gameplay() {
    let mut engine = doorway(13, 3);
    let bp = engine.active_bp.as_mut().unwrap();
    bp.set_tile(1, 2, TORCH, 0);
    bp.set_tile(1, 5, TORCH, 0);
    engine.tick();
    assert_eq!(cues(&mut engine), 1);
    let before = (engine.game.tick_count, engine.remaining_ticks, engine.kid.x);
    let tiles = engine.active_bp.as_ref().unwrap().blue_spec;
    let mut rng = engine.rng.clone();
    for _ in 0..30 {
        engine.tick_music();
        rng.next_u8();
        assert_eq!((engine.guard.posn, engine.guard.sword), (166, 0));
    }
    assert_eq!(engine.rng.next_u8(), rng.next_u8());
    assert_eq!(
        before,
        (engine.game.tick_count, engine.remaining_ticks, engine.kid.x)
    );
    assert_eq!(engine.active_bp.as_ref().unwrap().blue_spec, tiles);
    assert!(engine.take_audio_events().is_empty());

    engine.tick();
    assert_eq!(engine.guard.sword, 2);
    assert_eq!(engine.remaining_ticks, before.1 - 1);
    // The host can no longer animate stale torches once the cue has finished.
    let mut rng = engine.rng.clone();
    engine.tick_music();
    assert_eq!(engine.rng.next_u8(), rng.next_u8());
}

#[test]
fn pausing_does_not_spend_the_intro_window() {
    let mut engine = with_falling_floor();
    engine.tick();
    engine.toggle_pause();
    for _ in 0..32 {
        engine.tick();
    }
    engine.mover.mobs.clear();
    engine.toggle_pause();
    engine.tick();
    assert_eq!(engine.guard.sword, 0);
    assert_eq!(cues(&mut engine), 1);
}
