//! JAMPP clears an opener's link before triggering it. MAKERUBBLE retains it.
mod common;

use common::{flat_level, play};
use pop_core::anim::seqtable::SEQ_HARDLAND;
use pop_core::audio::{AudioQueue, SoundId};
use pop_core::game::character::Direction::Right;
use pop_core::game::level::Blueprint;
use pop_core::objects::{FallingFloor, MoverState};
use pop_core::physics::{ANGLE, block_edge};
use pop_core::render::bgdata::{
    DPRESSPLATE, FLOOR, GATE, GMAXVAL, PRESSPLATE, RUBBLE, UPRESSPLATE,
};

fn linked_plate(tile: u8) -> Blueprint {
    let mut bp = flat_level();
    bp.kid_start_block = 1;
    bp.set_tile(1, 5, tile, 9);
    // Link 9 targets room 1, tile 7. Link 0 starts a two-gate chain in room 5.
    bp.link_loc[9] = 0x80 | 0x20 | 7;
    bp.set_tile(1, 7, GATE, GMAXVAL - 4);
    bp.link_loc[0] = 0x20 | 2;
    bp.link_loc[1] = 0x80 | 0x20 | 8;
    for (index, loc) in [(0, 2), (1, 8)] {
        bp.link_map[index] = 0x20;
        bp.set_tile(5, loc, GATE, GMAXVAL - 4);
    }
    bp
}

#[test]
fn a_dead_kid_or_guard_jams_the_chain_at_zero_instead_of_the_old_link() {
    for guard in [false, true] {
        let mut bp = linked_plate(UPRESSPLATE);
        if guard {
            bp.gd_start_block[0] = 5;
        }
        let mut engine = play(2, bp);
        let x = block_edge(5) + ANGLE + 7;
        if guard {
            engine.guard.kill(2, &mut engine.audio);
            engine.guard.face = Right;
            engine.guard.x = x;
            engine.guard.jump_seq(SEQ_HARDLAND);
        } else {
            engine.kid.alive = false;
            engine.kid.hp = 0;
            engine.kid.face = Right;
            engine.kid.x = x;
            engine.kid.jump_seq(SEQ_HARDLAND);
        }
        engine.take_audio_events();
        engine.tick();
        let bp = engine.active_bp.as_ref().unwrap();
        assert_eq!(bp.tile(1, 5), Some((FLOOR, 0)));
        assert_eq!((bp.link_map[0], bp.link_map[9]), (0x25, 0), "guard {guard}");
        engine.tick();
        let bp = engine.active_bp.as_ref().unwrap();
        assert_eq!(bp.tile(1, 7), Some((GATE, GMAXVAL - 4)));
        for loc in [2, 8] {
            assert_eq!(bp.tile(5, loc), Some((GATE, 0xff)));
        }
        let sounds = engine.take_audio_events();
        assert_eq!(
            sounds
                .iter()
                .filter(|&&s| s == SoundId::PlateDown as u8)
                .count(),
            1
        );
    }
}

#[test]
fn the_timer_at_zero_controls_the_alert_and_the_permanent_lock() {
    for timer in [1, 2, 31] {
        let mut bp = linked_plate(UPRESSPLATE);
        bp.link_map[0] |= timer;
        let old_timer = if timer == 31 { 0 } else { 31 };
        bp.link_map[9] = old_timer;
        let mut mover = MoverState::new();
        let mut audio = AudioQueue::new();
        let fresh = mover.jam_pp(&mut bp, 1, 5, &mut audio);
        assert_eq!(fresh, timer < 2);
        assert_eq!(
            audio.drain_bytes().contains(&(SoundId::PlateDown as u8)),
            fresh
        );
        assert_eq!(bp.tile(1, 5), Some((FLOOR, 0)));
        assert_eq!(bp.link_map[0], 0x20 | if timer == 31 { 31 } else { 5 });
        assert_eq!(bp.link_map[9], old_timer);
        assert_eq!(
            mover.trobs.iter().filter(|t| t.dir == 2).count(),
            if timer == 31 { 0 } else { 2 }
        );
    }
}

#[test]
fn an_unlinked_zero_entry_never_falls_back_to_the_original_gate() {
    let mut bp = linked_plate(UPRESSPLATE);
    bp.link_loc[0] = 0xff;
    let mut mover = MoverState::new();
    assert!(mover.jam_pp(&mut bp, 1, 5, &mut AudioQueue::new()));
    assert_eq!((bp.link_map[0], bp.link_map[9]), (0x25, 0));
    assert_eq!(mover.trobs.len(), 1);
    assert_eq!(mover.trobs[0].loc, 5);
}

#[test]
fn closing_plates_retain_their_link_and_lower_the_original_gate() {
    let mut bp = linked_plate(PRESSPLATE);
    let mut mover = MoverState::new();
    assert!(mover.jam_pp(&mut bp, 1, 5, &mut AudioQueue::new()));
    assert!(!mover.jam_pp(&mut bp, 1, 5, &mut AudioQueue::new()));
    assert_eq!(bp.tile(1, 5), Some((DPRESSPLATE, 9)));
    assert_eq!((bp.link_map[0], bp.link_map[9]), (0x20, 5));
    assert!(
        mover
            .trobs
            .iter()
            .any(|t| (t.room, t.loc, t.dir) == (1, 7, 3))
    );
}

#[test]
fn living_fighters_and_falling_slabs_still_trigger_the_original_link() {
    let mut bp = linked_plate(UPRESSPLATE);
    let mut mover = MoverState::new();
    assert!(mover.push_pp(&mut bp, 1, 5, &mut AudioQueue::new()));
    assert_eq!(bp.tile(1, 5), Some((UPRESSPLATE, 9)));
    assert_eq!((bp.link_map[0], bp.link_map[9]), (0x20, 5));
    assert!(
        mover
            .trobs
            .iter()
            .any(|t| (t.room, t.loc, t.dir) == (1, 7, 1))
    );

    let mut engine = play(2, linked_plate(UPRESSPLATE));
    engine.mover.mobs.push(FallingFloor {
        room: 1,
        row: 0,
        x_col: 5 * 4,
        y: 60,
        vel: 1,
    });
    engine.tick();
    let bp = engine.active_bp.as_ref().unwrap();
    assert_eq!(bp.tile(1, 5).unwrap().0, RUBBLE);
    assert_eq!(bp.tile(1, 7), Some((GATE, 0xff)));
    assert_eq!((bp.link_map[0], bp.link_map[9]), (0x20, 5));
}
