//! SUBS.S CRUMBLE uses the same RND stream as the visible room and combat.
mod common;

use common::{flat_level, play};
use pop_core::Engine;
use pop_core::audio::SoundId;
use pop_core::game::level::Blueprint;
use pop_core::render::bgdata::{FLASK, LOOSE, SPACE, SWORD, TORCH};

fn ceiling(room: u8) -> Blueprint {
    let mut bp = flat_level();
    bp.kid_start_scrn = room;
    bp.room_links[usize::from(room) - 1].up = 1;
    bp.room_links[0].down = room;
    bp.set_tile(1, 27, LOOSE, 0);
    bp
}

#[test]
fn draws_right_to_left_only_for_loose_tiles_before_checking_if_they_can_fall() {
    let mut bp = ceiling(16);
    bp.blue_type[27] |= 0x20; // Required floor. Draw 1 is still consumed.
    bp.set_tile(1, 26, LOOSE, 3); // Already shaking. Draw 2 is consumed.
    bp.set_tile(1, 25, LOOSE, 0x81);
    // 24 is solid, so 23 gets draw 4.
    for loc in [21, 22, 23, 28] {
        bp.set_tile(1, loc, LOOSE, 0);
    }
    let mut engine = play(13, bp);
    let bp = engine.active_bp.as_ref().unwrap();
    assert_eq!(&bp.blue_spec[21..=28], &[0, 245, 252, 0, 247, 3, 0, 0]);
    let order: Vec<_> = engine.mover.trobs.iter().map(|t| t.loc).collect();
    assert_eq!(order, [25, 23, 22]);
    assert_eq!(engine.rng.next_u8(), 238);
    assert!(engine.mover.fast_redraw);
    assert!(
        !engine
            .take_audio_events()
            .contains(&(SoundId::LooseFloorShake as u8))
    );
}

#[test]
fn zero_delay_detaches_on_tick_ten_independent_of_the_display_clock() {
    for clock in [0, 12345] {
        let mut engine = Engine::new();
        engine.levels.insert(13, ceiling(23));
        engine.game.tick_count = clock;
        for _ in 0..15 {
            engine.rng.next_u8();
        }
        engine.select_level(13); // RND returns 144, whose low nibble is zero.
        assert_eq!(engine.rng.clone().next_u8(), 231);
        for tick in 0..10 {
            let bp = engine.active_bp.as_ref().unwrap();
            assert_eq!(bp.tile(1, 27), Some((LOOSE, tick)));
            assert!(engine.mover.mobs.is_empty());
            engine.tick();
        }
        assert_eq!(
            engine.active_bp.as_ref().unwrap().tile(1, 27).unwrap().0,
            SPACE
        );
        assert_eq!(engine.mover.mobs.len(), 1);
        assert_eq!(engine.mover.mobs[0].vel, 0);
    }
}

#[test]
fn reentry_reschedules_a_waiting_tile_once_and_keeps_an_active_countdown() {
    let mut engine = play(13, ceiling(23));
    let state = |e: &Engine| e.active_bp.as_ref().unwrap().tile(1, 27).unwrap().1;
    assert_eq!(state(&engine), 249);
    engine.select_room(23);
    assert_eq!(state(&engine), 249);
    engine.select_room(2);
    engine.select_room(23);
    assert_eq!(state(&engine), 246);
    assert_eq!(engine.mover.trobs.len(), 1);
    for _ in 0..11 {
        engine.tick();
    }
    assert_eq!(state(&engine), 1);
    let mut expected = engine.rng.clone();
    expected.next_u8();
    engine.select_room(2);
    engine.select_room(23);
    assert_eq!(state(&engine), 1);
    assert_eq!(engine.mover.trobs.len(), 1);
    assert_eq!(engine.rng.next_u8(), expected.next_u8());
}

#[test]
fn unrelated_rooms_levels_and_missing_neighbors_leave_rng_alone() {
    for (level, room, above) in [(12, 23, 1), (13, 22, 1), (13, 16, 0)] {
        let mut bp = ceiling(room);
        bp.room_links[usize::from(room) - 1].up = above;
        let mut engine = play(level, bp);
        assert_eq!(engine.rng.next_u8(), 23);
        assert!(engine.mover.trobs.is_empty());
    }
}

#[test]
fn visible_tiles_draw_before_the_ceiling_then_animate_in_reverse_order() {
    let mut bp = ceiling(23);
    bp.set_tile(23, 25, TORCH, 0);
    bp.set_tile(23, 14, FLASK, (3 << 5) | 4);
    bp.set_tile(23, 3, SWORD, 0);
    let mut engine = play(13, bp);
    let bp = engine.active_bp.as_mut().unwrap();
    // ADDTORCHES scans backwards using RND bytes 23, 138, 201. CRUMBLE gets 4.
    assert_eq!(bp.tile(23, 25), Some((TORCH, 7)));
    assert_eq!(bp.tile(23, 14), Some((FLASK, (3 << 5) | 6)));
    assert_eq!(bp.tile(23, 3), Some((SWORD, 9)));
    assert_eq!(bp.tile(1, 27), Some((LOOSE, 252)));
    bp.set_spec(23, 3, 1);
    engine.tick();
    // MainLoop takes 43, the sword resets with 238 and the torch gets 189.
    let bp = engine.active_bp.as_mut().unwrap();
    assert_eq!(bp.tile(23, 3), Some((SWORD, 86)));
    assert_eq!(bp.tile(23, 14), Some((FLASK, (3 << 5) | 7)));
    assert_eq!(bp.tile(23, 25), Some((TORCH, 8)));
    assert_eq!(engine.rng.clone().next_u8(), 200);
    bp.set_spec(23, 3, 0);
    engine.tick();
    assert_eq!(
        engine.active_bp.as_ref().unwrap().tile(23, 3),
        Some((SWORD, 255))
    );
    assert_eq!(engine.rng.next_u8(), 18);
}
