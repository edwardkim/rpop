//! Check what a guard facing away from the Kid hears during a gameplay tick.
mod common;

use common::{flat_level, play};
use pop_core::Engine;
use pop_core::anim::seqtable::{SEQ_GUARDENGARDE, SEQ_HANGSTRAIGHT, SEQ_STAND};
use pop_core::audio::SoundId;
use pop_core::game::character::Direction::{Left, Right};
use pop_core::objects::{FallingFloor, Trob};
use pop_core::physics::floor_y_for;
use pop_core::render::bgdata::{FFALLING, FLOOR, GATE, LOOSE, PRESSPLATE, RUBBLE, UPRESSPLATE};

fn behind_guard() -> Engine {
    let mut bp = flat_level();
    bp.gd_start_block[0] = 8;
    bp.link_loc[0] = 0xff; // An unlinked plate still makes a sound.
    let mut engine = play(2, bp);
    engine.kid.has_sword = false;
    engine.kid.face = Right;
    engine.kid.jump_seq(SEQ_STAND);
    engine.kid.anim_char(&mut engine.audio);
    engine.kid.reread_blocks();
    engine.audio.drain_bytes();
    assert_eq!(engine.kid.block_x, 5);
    assert_eq!((engine.guard.face, engine.guard.posn), (Right, 166));
    engine
}

#[test]
fn only_a_fresh_plate_alerts_the_guard() {
    for plate in [PRESSPLATE, UPRESSPLATE] {
        for timer in [0, 1, 2, 30, 31] {
            let mut engine = behind_guard();
            let bp = engine.active_bp.as_mut().unwrap();
            bp.set_tile(1, 5, plate, 0);
            bp.link_map[0] = 0xa0 | timer;
            engine.tick();
            let sounds = engine.audio.drain_bytes();
            let fresh = timer < 2;
            assert_eq!(sounds.contains(&(SoundId::PlateDown as u8)), fresh);
            assert_eq!(
                engine.guard.face == Left,
                fresh,
                "plate {plate}, timer {timer}"
            );
            assert!(!engine.guard.alert_heard);
            assert_eq!(
                engine.active_bp.as_ref().unwrap().link_map[0],
                0xa0 | if timer == 31 { 31 } else { 5 }
            );
        }
    }
}

#[test]
fn loose_floor_contact_alerts_even_if_the_tile_cannot_break() {
    for (flag, state) in [(0, 0), (0x20, 0), (0, 3)] {
        let mut engine = behind_guard();
        let bp = engine.active_bp.as_mut().unwrap();
        bp.blue_type[5] = LOOSE | flag;
        bp.blue_spec[5] = state;
        engine.tick();
        assert_eq!(engine.guard.face, Left, "flag {flag}, state {state}");
        let sounds = engine.audio.drain_bytes();
        assert_eq!(
            sounds.contains(&(SoundId::LooseFloorShake as u8)),
            flag == 0 && state == 0
        );
    }
}

#[test]
fn gate_push_alerts_on_contact_and_not_while_open() {
    let mut engine = behind_guard();
    engine.active_bp.as_mut().unwrap().set_tile(1, 4, GATE, 160);
    engine.kid.x = 138;
    engine.tick();
    assert_eq!((engine.kid.x, engine.guard.face), (138, Right));
    engine.active_bp.as_mut().unwrap().set_spec(1, 4, 0);
    engine.tick();
    assert_eq!((engine.kid.x, engine.guard.face), (143, Left));
    assert_eq!(engine.audio.drain_bytes(), [SoundId::BumpWall as u8]);
}

#[test]
fn hanging_against_a_wall_issues_a_tap_and_a_sound() {
    let mut engine = behind_guard();
    engine.kid.jump_seq(SEQ_HANGSTRAIGHT);
    engine.tick();
    assert_eq!(engine.kid.posn, 92);
    assert_eq!(engine.guard.face, Left);
    assert!(
        engine
            .audio
            .drain_bytes()
            .contains(&(SoundId::BumpWall as u8))
    );
}

#[test]
fn guard_contact_after_the_ai_step_is_heard_on_the_next_tick() {
    for tile in [UPRESSPLATE, LOOSE] {
        let mut engine = behind_guard();
        let foot = engine.guard.block_x as usize;
        engine
            .active_bp
            .as_mut()
            .unwrap()
            .set_tile(1, foot, tile, 0);
        engine.tick();
        assert_eq!(engine.guard.face, Right);
        assert!(engine.guard.alert_heard, "tile {tile}");
        engine.tick();
        assert_eq!(engine.guard.face, Left);
        // The turn leaves the guard on the same tile. Only loose floor
        // reports a second contact while the plate is already depressed.
        assert_eq!(engine.guard.alert_heard, tile == LOOSE);
    }
}

#[test]
fn silent_tap_stays_pending_during_combat_but_does_not_follow_a_new_guard() {
    let mut engine = behind_guard();
    engine.guard.sword = 2;
    engine.guard.jump_seq(SEQ_GUARDENGARDE);
    engine.guard.anim_char(&mut engine.audio);
    assert!(engine.guard.alert_heard);
    assert!(engine.audio.drain_bytes().is_empty());
    engine.tick();
    assert!(engine.guard.alert_heard);
    let bp = engine.active_bp.as_mut().unwrap();
    bp.gd_start_block[1] = 4;
    engine.guard.on_room_cut(bp, 2, 1, 2, Some(1));
    assert_eq!(engine.guard.room, 2);
    assert!(!engine.guard.alert_heard);
}

#[test]
fn nearby_kid_on_the_same_row_triggers_combat_instead_of_a_turn() {
    for (distance, sword) in [(-9, 0), (-8, 2), (-1, 2)] {
        let mut engine = behind_guard();
        engine.kid.x = engine.guard.x + distance;
        engine.kid.reread_blocks();
        engine.tick();
        assert_eq!((engine.guard.face, engine.guard.sword), (Right, sword));
    }
}

#[test]
fn noise_on_another_row_only_turns_a_guard_outside_the_overlap() {
    for (distance, face) in [(-5, Left), (-4, Right), (-1, Right), (1, Right)] {
        let mut engine = behind_guard();
        engine.kid.x = engine.guard.x + distance;
        engine.kid.block_y = 1;
        engine.kid.y = floor_y_for(1);
        engine.kid.reread_blocks();
        engine.guard.alert_heard = true;
        engine.tick();
        assert_eq!((engine.guard.face, engine.guard.sword), (face, 0));
        assert!(!engine.guard.alert_heard);
    }
}

fn falling_slab() -> FallingFloor {
    FallingFloor {
        room: 1,
        x_col: 4,
        y: 60,
        vel: 1,
        row: 0,
    }
}

#[test]
fn a_slab_only_alerts_on_a_fresh_plate_and_the_linked_gate_moves_immediately() {
    for (tile, timer, turns) in [
        (FLOOR, 0, false),
        (UPRESSPLATE, 2, false),
        (UPRESSPLATE, 1, true),
    ] {
        let mut engine = behind_guard();
        let bp = engine.active_bp.as_mut().unwrap();
        bp.set_tile(1, 1, tile, 0);
        bp.set_tile(1, 2, GATE, 0);
        bp.link_loc[0] = 0x80 | 0x20 | 2; // only target, room 1, tile 2
        bp.link_map[0] = timer;
        if timer == 2 {
            // The plate would come up this tick if the slab did not hit first.
            engine.mover.trobs.push(Trob {
                room: 1,
                loc: 1,
                dir: 1,
            });
        }
        engine.mover.mobs.push(falling_slab());
        engine.tick();
        let bp = engine.active_bp.as_ref().unwrap();
        assert_eq!(bp.tile(1, 1).unwrap().0, RUBBLE);
        assert_eq!(bp.tile(1, 2).unwrap().1, if tile == FLOOR { 0 } else { 4 });
        assert_eq!(engine.guard.face == Left, turns);
        let sounds = engine.audio.drain_bytes();
        assert!(sounds.contains(&(SoundId::LooseFloorCrash as u8)));
        assert!(!sounds.contains(&(SoundId::PlateUp as u8)));
        assert_eq!(sounds.contains(&(SoundId::PlateDown as u8)), turns);
    }
}

#[test]
fn a_newly_detached_floor_waits_for_the_next_tick_before_falling() {
    let mut engine = behind_guard();
    let bp = engine.active_bp.as_mut().unwrap();
    bp.set_tile(1, 1, LOOSE, 0);
    engine
        .mover
        .break_loose(bp, 1, 1, FFALLING - 1, &mut engine.audio);
    engine.tick();
    assert_eq!(engine.mover.mobs.len(), 1);
    assert_eq!(engine.mover.mobs[0].vel, 0);
    assert_eq!(engine.guard.face, Right);
    engine.tick();
    assert_eq!(engine.mover.mobs[0].vel, 3);
}
