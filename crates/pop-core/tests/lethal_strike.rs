//! STABCHAR (MISC.S:380-443) and landing after a lethal sword hit (CTRL.S:166).
mod common;

use pop_core::Engine;
use pop_core::anim::seqtable::{SEQ_FASTSTRIKE, SEQ_STAND};
use pop_core::audio::SoundId;
use pop_core::combat::resolve_sword_combat;
use pop_core::game::character::Direction::{self, Left, Right};
use pop_core::physics::{ANGLE, block_edge, dir_step, floor_y_for};
use pop_core::render::bgdata::{BLOCK, FLOOR, PANELWOF, PILLARTOP, SPACE, SPIKES};

#[derive(Clone, Copy, Debug)]
enum Target {
    Kid,
    Guard,
}

#[derive(Debug)]
struct Hit {
    hp: u8,
    row: i16,
    y: i16,
    pose: u8,
    retreat: i16,
}

fn strike(target: Target, face: Direction, distance: i16, rear: u8, hp: u8, armed: bool) -> Hit {
    strike_and_engine(target, face, distance, rear, hp, armed).0
}

fn strike_and_engine(
    target: Target,
    face: Direction,
    distance: i16,
    rear: u8,
    hp: u8,
    armed: bool,
) -> (Hit, Engine) {
    let mut bp = common::flat_level();
    bp.gd_start_block[0] = 5;
    let forward = dir_step(face);
    bp.set_tile(1, (5 - forward) as usize, rear, 0);
    let mut engine = common::play(2, bp);
    let kid = &mut engine.kid;
    let guard = &mut engine.guard;
    let other = if face == Right { Left } else { Right };
    // Place the victim by their own foot, independent of STABCHAR's GETDIST.
    let foot = block_edge(5)
        + ANGLE
        + if face == Left {
            distance
        } else {
            13 - distance
        };
    let sword = if armed { 2 } else { 0 };
    // Start slightly above the floor to distinguish the ground snap from a fall.
    let y = floor_y_for(0) - 2;
    let x = match target {
        Target::Kid => {
            kid.hp = hp;
            kid.y = y;
            kid.face = face;
            kid.sword_drawn = sword;
            kid.posn = if armed { 171 } else { 15 };
            kid.reread_blocks();
            kid.x += foot - kid.base_x();
            guard.x = kid.x + 8 * forward;
            guard.face = other;
            guard.sword = 2;
            guard.posn = 154;
            kid.x
        }
        Target::Guard => {
            guard.hp = hp;
            guard.y = y;
            guard.face = face;
            guard.sword = sword;
            guard.posn = if armed { 171 } else { 166 };
            guard.reread_blocks();
            guard.x += foot - guard.base_x();
            kid.x = guard.x + 8 * forward;
            kid.face = other;
            kid.sword_drawn = 2;
            kid.posn = 154;
            guard.x
        }
    };
    kid.reread_blocks();
    guard.reread_blocks();
    resolve_sword_combat(
        engine.active_bp.as_ref().unwrap(),
        2,
        kid,
        guard,
        &[],
        &mut engine.audio,
    );
    let (hp, alive, row, y, pose, now) = match target {
        Target::Kid => (kid.hp, kid.alive, kid.block_y, kid.y, kid.posn, kid.x),
        Target::Guard => (
            guard.hp,
            guard.alive,
            guard.block_y,
            guard.y,
            guard.posn,
            guard.x,
        ),
    };
    assert_eq!(alive, hp > 0);
    let hit = Hit {
        hp,
        row,
        y,
        pose,
        retreat: (x - now) * forward,
    };
    (hit, engine)
}

#[test]
fn deaths_with_getdist_below_four_stay_on_the_floor() {
    // DoShad leaves frame 154 (+10) in Fdx/Fcheck for a hit on Kid.
    // Kid's frame 171 (-13) puts his foot 23 pixels behind that reference.
    // Thus 12 pixels from the foot gives GETDIST = (12 - 23) mod 14 = 3.
    for (target, distance) in [(Target::Kid, 12), (Target::Guard, 3)] {
        for face in [Left, Right] {
            let hit = strike(target, face, distance, SPACE, 1, true);
            assert_eq!((hit.hp, hit.row, hit.pose, hit.retreat), (0, 0, 179, 0));
            assert_eq!(hit.y, floor_y_for(0));
        }
    }
}

#[test]
fn lethal_hits_push_both_fighters_back_by_fourteen_minus_getdist() {
    for (target, cases) in [
        (Target::Guard, [(4, 10), (9, 5), (13, 1)]),
        (Target::Kid, [(13, 10), (4, 5), (8, 1)]),
    ] {
        for face in [Left, Right] {
            for (distance, retreat) in cases {
                let hit = strike(target, face, distance, SPACE, 1, true);
                assert_eq!((hit.hp, hit.row, hit.pose), (0, 1, 102));
                assert_eq!(hit.retreat, retreat, "{target:?} {face:?} {distance}");
                assert_eq!(hit.y, floor_y_for(0) - 3);
            }
        }
    }
}

#[test]
fn only_an_empty_tile_behind_the_victim_allows_a_lethal_fall() {
    for target in [Target::Kid, Target::Guard] {
        for rear in [FLOOR, BLOCK, PILLARTOP, PANELWOF] {
            let hit = strike(target, Right, 4, rear, 1, true);
            assert_eq!(
                (hit.row, hit.pose, hit.retreat),
                (0, 179, 0),
                "{target:?} {rear}"
            );
        }
    }
}

#[test]
fn a_defenseless_victim_can_fall_even_at_full_health() {
    for (target, distance) in [(Target::Kid, 7), (Target::Guard, 8)] {
        let hit = strike(target, Left, distance, SPACE, 3, false);
        assert_eq!((hit.hp, hit.row, hit.pose, hit.retreat), (0, 1, 102, 6));
    }
}

#[test]
fn do_shad_leaves_its_last_loaded_frame_for_the_kids_edge_distance() {
    // GETBEHIND uses Kid's column. GETDIST uses Kid's X and face but the
    // guard's +10 (154) or +3 (153) if animation took him past the cutoff.
    for (kid_x, guard_x, rear_col, expected_x) in [
        (134, 140, 3, 124), // foot at 131 gives 3, but GETDIST(144) gives 4
        (197, 210, 8, 194), // last visible position, GETDIST(207) gives 11
        (197, 211, 8, 187), // DoShad skips SETUPCHAR, GETDIST(200) gives 4
    ] {
        let mut bp = common::flat_level();
        bp.gd_start_block[0] = 5;
        bp.set_tile(1, rear_col, SPACE, 0);
        let mut engine = common::play(2, bp);
        engine.kid.has_sword = false;
        engine.kid.face = Right;
        engine.kid.x = kid_x;
        engine.kid.jump_seq(SEQ_STAND);
        engine.kid.reread_blocks();
        engine.guard.x = guard_x;
        engine.guard.face = Left;
        engine.guard.sword = 2;
        engine.guard.jump_seq(SEQ_FASTSTRIKE);
        for _ in 0..3 {
            engine.guard.anim_char(&mut engine.audio);
        }
        assert_eq!(engine.guard.posn, 153);
        engine.tick();
        assert_eq!(engine.guard.posn, 154);
        assert_eq!(
            (engine.kid.x, engine.kid.posn, engine.kid.hp),
            (expected_x, 102, 0),
            "guard at {guard_x}"
        );
    }
}

#[test]
fn a_nonlethal_hit_keeps_the_victim_on_the_current_floor() {
    for target in [Target::Kid, Target::Guard] {
        let hit = strike(target, Left, 8, SPACE, 2, true);
        assert_eq!((hit.hp, hit.row, hit.pose, hit.retreat), (1, 0, 172, 0));
        assert_eq!(hit.y, floor_y_for(0));
    }
}

#[test]
fn a_lethal_fall_ends_in_a_hard_landing_or_impalement() {
    for target in [Target::Guard, Target::Kid] {
        for tile in [FLOOR, SPIKES] {
            let (hit, mut engine) = strike_and_engine(target, Right, 4, SPACE, 1, true);
            assert_eq!(hit.pose, 102);
            for col in 10..20 {
                engine.active_bp.as_mut().unwrap().set_tile(1, col, tile, 2);
            }
            engine.audio.drain_bytes();
            for _ in 0..5 {
                engine.tick();
            }
            let kid = &engine.kid;
            let guard = &engine.guard;
            let state = match target {
                Target::Kid => (kid.alive, kid.hp, kid.sword_drawn, kid.posn, kid.y),
                Target::Guard => (guard.alive, guard.hp, guard.sword, guard.posn, guard.y),
            };
            // CTRL.S:146–148 checks spikes directly underfoot before CharLife.
            let (pose, y, sound) = if tile == SPIKES {
                (177, floor_y_for(1), SoundId::Impaled)
            } else {
                (185, floor_y_for(1) - 2, SoundId::Splat)
            };
            assert_eq!(state, (false, 0, 0, pose, y), "{target:?} tile {tile}");
            let sounds = engine.audio.drain_bytes();
            assert!(!sounds.contains(&(SoundId::GuardDefeatMusic as u8)));
            assert_eq!(sounds.iter().filter(|&&s| s == sound as u8).count(), 1);
        }
    }
}

#[test]
fn falling_out_of_the_room_does_not_count_a_second_guard_defeat() {
    let (_, mut engine) = strike_and_engine(Target::Guard, Right, 4, SPACE, 1, true);
    engine.active_bp.as_mut().unwrap().blue_type[10..30].fill(SPACE);
    for _ in 0..10 {
        engine.tick();
    }
    assert!(!engine.guard.active);
    assert!(engine.guard.removed_rooms[0]);
    let sounds = engine.audio.drain_bytes();
    assert_eq!(
        sounds
            .iter()
            .filter(|&&s| s == SoundId::GuardDefeatMusic as u8)
            .count(),
        1
    );
}
