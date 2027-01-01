//! ENEMYCOLL and CHECKSLICE2 through the gameplay loop.
mod common;

use common::{flat_level, play};
use pop_core::Engine;
use pop_core::anim::seqtable::{SEQ_ALERTSTAND, SEQ_BUMPENGBACK, SEQ_GUARDENGARDE, SEQ_RETREAT};
use pop_core::audio::SoundId;
use pop_core::game::character::Direction::{self, Left, Right};
use pop_core::objects::Trob;
use pop_core::render::bgdata::{BLOCK, GATE, PANELWIF, PANELWOF, SLICER};
use pop_core::video::sprite::IMG_TABLE_BASE_ADDR;

// A synthetic character table. All images share a single blank sprite.
fn encounter(face: Direction, x: i16, width: u8, height: u8) -> Engine {
    let mut bp = flat_level();
    bp.kid_start_block = 1;
    bp.gd_start_block[0] = 5;
    let mut engine = play(2, bp);
    let mut images = vec![16];
    for _ in 0..16 {
        images.extend((IMG_TABLE_BASE_ADDR + 33).to_le_bytes());
    }
    images.extend([width, height]);
    images.resize(35 + usize::from(width) * usize::from(height), 0);
    engine.load_image_table("IMG.CHTAB4.GD", &images).unwrap();
    engine.kid.has_sword = false;
    engine.guard.face = face;
    engine.guard.x = x;
    engine.guard.sword = 2;
    engine.guard.jump_seq(SEQ_GUARDENGARDE);
    engine.audio.drain_bytes();
    engine
}

#[test]
fn the_blade_must_overlap_the_body_even_when_the_foot_is_on_the_slicer() {
    // Column 5's blade spans 135..137. In frame 158 the guard is 14 pixels wide
    // and his foot lies 13 pixels behind X. Touching either edge is safe.
    for (face, x, spec, sliced) in [
        (Right, 135, 2, false),
        (Right, 136, 2, true), // foot in column 4
        (Right, 150, 0x82, true),
        (Right, 151, 2, false), // foot in column 5
        (Left, 121, 2, false),
        (Left, 122, 2, true),
        (Left, 135, 0x81, false),
        (Left, 135, 3, false),
    ] {
        let mut engine = encounter(face, x, 4, 39);
        engine
            .active_bp
            .as_mut()
            .unwrap()
            .set_tile(1, 5, SLICER, spec);
        engine.tick();
        assert_eq!(!engine.guard.alive, sliced, "{face:?} x={x}, spec={spec}");
        let blade = engine.active_bp.as_ref().unwrap().tile(1, 5).unwrap().1;
        if sliced {
            assert_eq!(blade, 0x82);
            assert_eq!(engine.guard.posn, 178);
            assert_eq!(engine.guard.x, if face == Right { 143 } else { 127 });
        } else {
            assert_eq!(blade, spec);
            assert_eq!(engine.guard.x, x);
        }
    }
}

#[test]
fn closing_blade_and_guard_death_each_sound_once() {
    let mut engine = encounter(Right, 148, 4, 39);
    engine.active_bp.as_mut().unwrap().set_tile(1, 5, SLICER, 1);
    engine.mover.trobs.push(Trob {
        room: 1,
        loc: 5,
        dir: 1,
    });
    engine.tick();
    assert!(!engine.guard.alive);
    let sounds = engine.audio.drain_bytes();
    for cue in [SoundId::ChopperSlice, SoundId::Splat] {
        assert_eq!(sounds.iter().filter(|&&id| id == cue as u8).count(), 1);
    }
    engine.tick();
    assert!(!engine.audio.drain_bytes().contains(&(SoundId::Splat as u8)));
}

#[test]
fn retreat_checks_a_gate_or_panel_one_column_to_the_left_only_when_facing_right() {
    // Retreat moves X from 141 to 138. Frame 160 extends to 123 on the
    // left, so the back must move 11 pixels to clear the barrier at 134.
    for (object, spec, bumped) in [
        (GATE, 127, true),
        (GATE, 128, false), // (128 >> 2) + 6 covers all 38 lines
        (PANELWIF, 0, true),
        (PANELWOF, 0, false),
        (BLOCK, 0, false),
    ] {
        let mut engine = encounter(Right, 141, 5, 38);
        engine.guard.jump_seq(SEQ_RETREAT);
        engine
            .active_bp
            .as_mut()
            .unwrap()
            .set_tile(1, 4, object, spec);
        engine.tick();
        assert_eq!(
            engine.guard.x,
            if bumped { 149 } else { 138 },
            "tile {object}, spec {spec}"
        );
        assert_eq!(engine.guard.action, if bumped { 5 } else { 1 });
        assert_eq!(engine.guard.posn, 160);
    }
    let mut engine = encounter(Left, 125, 5, 38);
    engine.guard.jump_seq(SEQ_RETREAT);
    engine.active_bp.as_mut().unwrap().set_tile(1, 5, GATE, 0);
    engine.tick();
    assert_eq!((engine.guard.x, engine.guard.action), (128, 1));
}

#[test]
fn a_barrier_underfoot_pushes_only_by_the_actual_overlap() {
    for (object, x, expected) in [
        (BLOCK, 125, 121),
        (GATE, 134, 133),
        (PANELWIF, 134, 133),
        (PANELWIF, 135, 133),
    ] {
        let mut engine = encounter(Left, x, 4, 39);
        // Frame 158 points the feet 13 pixels right of X into column 5.
        engine.active_bp.as_mut().unwrap().set_tile(1, 5, object, 0);
        engine.tick();
        assert_eq!(engine.guard.x, expected, "tile {object}, x={x}");
        assert_eq!((engine.guard.action, engine.guard.posn), (5, 160));
    }
}

#[test]
fn a_sheathed_or_already_bumped_guard_is_not_pushed() {
    for (sword, seq) in [(0, SEQ_ALERTSTAND), (2, SEQ_BUMPENGBACK)] {
        let mut engine = encounter(Right, 135, 5, 38);
        engine.guard.sword = sword;
        engine.guard.jump_seq(seq);
        let col = if sword == 0 { 4 } else { 5 };
        engine.active_bp.as_mut().unwrap().set_tile(1, col, GATE, 0);
        engine.tick();
        assert_eq!(engine.guard.x, 135);
    }
}

#[test]
fn the_gate_in_the_previous_room_uses_the_visible_rooms_coordinates() {
    let mut engine = encounter(Right, 72, 5, 38);
    engine.guard.jump_seq(SEQ_RETREAT);
    let bp = engine.active_bp.as_mut().unwrap();
    bp.room_links[0].left = 2;
    bp.room_links[1].right = 1;
    bp.set_tile(2, 9, GATE, 127);
    engine.tick();
    assert_eq!((engine.guard.x, engine.guard.action), (79, 5));
}

#[test]
fn the_blade_in_the_next_room_keeps_its_local_column() {
    // The guard spans 192..206. Translating the next blade to 205..207
    // like a gate would make it cut the guard before the room changes.
    let mut engine = encounter(Right, 206, 4, 39);
    let bp = engine.active_bp.as_mut().unwrap();
    bp.room_links[0].right = 2;
    bp.room_links[1].left = 1;
    bp.set_tile(2, 0, SLICER, 2);
    engine.tick();
    assert_eq!((engine.guard.room, engine.guard.block_x), (1, 9));
    assert!(engine.guard.alive);
    assert_eq!(engine.active_bp.as_ref().unwrap().tile(2, 0).unwrap().1, 2);
}
