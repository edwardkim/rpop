//! ShadProg5, using the first tick with gate state >= 20 as playback tick 1.
mod common;

use pop_core::Engine;
use pop_core::audio::SoundId;
use pop_core::game::character::Direction::{Left, Right};
use pop_core::input::InputState;
use pop_core::render::bgdata::{FLASK, FLOOR, GATE};

fn thief_room(gate: u8) -> Engine {
    let mut bp = common::flat_level();
    bp.kid_start_scrn = 24;
    bp.kid_start_block = 17;
    // The first few steps take place on the floor in the adjacent room.
    bp.room_links[23].left = 11;
    bp.room_links[10].right = 24;
    bp.set_tile(24, 1, GATE, gate);
    bp.set_tile(24, 3, FLASK, 2 << 5);
    let engine = common::play(5, bp);
    assert!(engine.guard.active);
    assert_eq!((engine.guard.room, engine.guard.char_id), (24, 1));
    engine
}

fn flask(engine: &Engine) -> (u8, u8) {
    engine.active_bp.as_ref().unwrap().tile(24, 3).unwrap()
}

#[test]
fn gate_threshold_starts_with_center_then_playback_outlives_the_open_gate() {
    let mut engine = thief_room(19);
    for _ in 0..12 {
        engine.tick();
        assert_eq!((engine.guard.x, engine.guard.posn), (55, 15));
    }
    engine.active_bp.as_mut().unwrap().set_spec(24, 1, 20);
    engine.tick();
    assert_eq!((engine.guard.x, engine.guard.posn), (55, 15));
    engine.active_bp.as_mut().unwrap().set_spec(24, 1, 0);
    engine.tick();
    assert_eq!((engine.guard.x, engine.guard.posn), (55, 1));
    for _ in 3..=26 {
        engine.tick();
    }
    assert_eq!(flask(&engine), (FLOOR, 0));
}

#[test]
fn prerecorded_commands_run_through_stopping_stooping_drinking_and_turning() {
    let mut engine = thief_room(20);
    let initial_phase = 7; // RND starts with 23.
    assert_eq!(flask(&engine), (FLASK, (2 << 5) | initial_phase));
    for tick in 1..=83 {
        engine.tick();
        let shadow = &engine.guard;
        assert_eq!(shadow.active, tick < 83, "tick {tick}");
        let expected = if tick < 26 {
            let phase = (initial_phase + tick - 1) % 8 + 1;
            (FLASK, (2 << 5) | phase)
        } else {
            (FLOOR, 0)
        };
        assert_eq!(flask(&engine), expected, "tick {tick}");
        // CTRL.S only stops at running poses 7/11 and only turns at a
        // standing pose. Input changes at 14 and 45 do not skip the animation.
        let expected = match tick {
            14 => (88, 13, Right),
            16 => (95, 7, Right),
            17 => (95, 53, Right),
            22 => (104, 50, Right),
            // Pose 50 puts the foot at 101, five pixels from the edge.
            // PickItUp adds 5-2, then STOOP adds one more (CTRL.S:2131–2141).
            23 => (108, 107, Right),
            25 => (110, 109, Right),
            26 => (114, 191, Right),
            29 => (114, 194, Right),
            43 => (114, 205, Right),
            45 => (114, 201, Right),
            46 => (114, 198, Right),
            47 => (110, 15, Right),
            48 => (104, 45, Left),
            51 => (102, 48, Left),
            52 => (103, 1, Left),
            81 => (15, 14, Left),
            82 => (11, 7, Left),
            _ => continue,
        };
        assert_eq!(
            (shadow.x, shadow.posn, shadow.face),
            expected,
            "tick {tick}"
        );
    }
}

#[test]
fn shadow_potion_has_no_player_effect_and_leaves_player_inputs_alone() {
    let mut engine = thief_room(20);
    engine.kid.hp = 1;
    engine.set_input(InputState::ACTION);
    engine.audio.drain_bytes();
    for _ in 0..83 {
        engine.tick();
        let kid = &engine.kid;
        assert_eq!((kid.hp, kid.max_hp, kid.sword_drawn), (1, 3, 0));
        assert!(kid.has_sword && kid.ctrl.btn && kid.ctrl.clr_btn);
        assert!(kid.pending_potion.is_none() && kid.flash_rgb.is_none());
        assert_eq!((engine.demo.active, engine.demo.frame), (false, 0));
    }
    let sounds = engine.audio.drain_bytes();
    for cue in [
        SoundId::ShortPotionMusic,
        SoundId::LifePotionMusic,
        SoundId::PotionDrink,
    ] {
        assert!(!sounds.contains(&(cue as u8)), "{cue:?}");
    }
    assert_eq!(flask(&engine), (FLOOR, 0));
}

#[test]
fn a_missing_potion_cannot_be_drunk_after_the_shadow_stoops() {
    let mut engine = thief_room(20);
    for _ in 0..25 {
        engine.tick();
    }
    engine.active_bp.as_mut().unwrap().set_tile(24, 3, FLOOR, 0);
    engine.tick();
    assert_eq!(engine.guard.posn, 110);
    assert_eq!(flask(&engine), (FLOOR, 0));
}

#[test]
fn revisiting_restarts_playback_only_while_the_flask_remains() {
    let mut engine = thief_room(20);
    for _ in 0..13 {
        engine.tick();
    }
    engine.select_room(11);
    engine.select_room(24);
    engine.tick();
    assert_eq!((engine.guard.x, engine.guard.posn), (55, 15));
    for _ in 2..=26 {
        engine.tick();
    }
    engine.select_room(11);
    engine.select_room(24);
    assert!(!engine.guard.active);
    let next_phase = engine.rng.clone().next_u8() & 7;
    engine.select_level(5);
    assert_eq!(flask(&engine), (FLASK, (2 << 5) | next_phase));
    engine.tick();
    assert!(engine.guard.active);
    assert_eq!((engine.guard.x, engine.guard.posn), (55, 15));
}
