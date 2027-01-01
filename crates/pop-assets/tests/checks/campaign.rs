//! A continuous check of level transitions with shortcuts inside each level.
//! Stage Kid near switches, exits and the final blow. Let gameplay advance
//! every level, play the intermissions, and return from the ending.

use super::{original_engine_with_images, original_princess_room};
use pop_core::anim::seqtable::SEQ_FASTSTRIKE;
use pop_core::game::character::Direction::{Left, Right};
use pop_core::input::InputState;
use pop_core::physics::{ANGLE, block_edge, floor_y_for};
use pop_core::render::bgdata::EXIT;
use pop_core::title::TitleScreen;
use pop_core::{Engine, INITIAL_TIMER_TICKS, ViewMode};

fn stand(engine: &mut Engine, (room, tile): (u8, i16)) {
    engine.select_room(room);
    let kid = &mut engine.kid;
    kid.x = block_edge(tile % 10) + ANGLE + 7;
    kid.block_y = tile / 10;
    kid.y = floor_y_for(kid.block_y);
    kid.face = Left;
    kid.reread_blocks();
    kid.reset_cd_buffers();
}

fn tick(engine: &mut Engine, count: u32) {
    for _ in 0..count {
        engine.tick();
    }
}

fn tap(engine: &mut Engine, button: u16) {
    engine.set_input(button);
    engine.tick();
    engine.set_input(0);
}

fn final_blow(engine: &mut Engine) {
    // AUTO.S resolves simultaneous strikes in Kid's favor. Stage both
    // combatants at sword range, then use the controller for Kid's strike.
    assert!(engine.guard.alive);
    engine.guard.hp = 1;
    engine.guard.sword = 2;
    engine.guard.jump_seq(SEQ_FASTSTRIKE);
    let (guard_face, kid_face, offset) = match engine.current_level() {
        10 => (Right, Left, 5),
        13 => (Left, Right, -5),
        _ => unreachable!(),
    };
    engine.guard.face = guard_face;
    let kid = &mut engine.kid;
    kid.face = kid_face;
    kid.x = engine.guard.x + offset;
    kid.y = engine.guard.y;
    kid.block_y = engine.guard.block_y;
    kid.sword_drawn = 2;
    kid.posn = 158;
    kid.reread_blocks();
    kid.reset_cd_buffers();
    tap(engine, InputState::ACTION);
    tick(engine, 3);
    assert!(!engine.guard.alive);
    assert_eq!(engine.kid.hp, 4);
}

fn climb(engine: &mut Engine, exit: (u8, i16)) {
    let level = engine.current_level();
    tick(engine, 43);
    assert_eq!(
        engine
            .active_bp
            .as_ref()
            .unwrap()
            .tile(exit.0, exit.1 as usize),
        Some((EXIT, 43 * 4)),
        "level {level}, exit in room {}",
        exit.0
    );
    stand(engine, exit);
    if level == 10 {
        final_blow(engine);
        tick(engine, 30); // Let Kid sheathe his sword beside the stairs.
    }
    tap(engine, InputState::UP);
    assert_eq!(engine.kid.posn, 217, "level {level}");
}

fn leave_level(engine: &mut Engine, level: u8) {
    match level {
        6 => stand(engine, (1, 4)), // Plunge into level 7.
        12 => {
            stand(engine, (13, 10));
            engine.set_input(InputState::LEFT); // Cross into room 23.
        }
        13 => {
            engine.select_room(1);
            final_blow(engine);
            assert!(engine.guard.vizier_killed && engine.mover.exit_open);
            climb(engine, (3, 13));
        }
        _ => {
            // Original switch and staircase coordinates (room, tile).
            let (plate, exit) = match level {
                1 => ((9, 0), (9, 13)),
                2 => ((9, 11), (23, 13)),
                3 => ((6, 8), (6, 23)),
                4 => ((4, 17), (24, 12)),
                5 => ((18, 18), (18, 13)),
                7 => ((3, 28), (3, 23)),
                8 => ((3, 7), (3, 21)),
                9 => ((5, 1), (5, 23)),
                10 => ((8, 1), (8, 23)),
                11 => ((13, 12), (24, 16)),
                _ => unreachable!(),
            };
            stand(engine, plate);
            engine.tick();
            climb(engine, exit);
        }
    }
    for _ in 0..48 {
        if engine.current_level() != level {
            break;
        }
        engine.tick();
    }
    engine.set_input(0);
    assert_eq!(engine.current_level(), level + 1, "leaving level {level}");
}

fn run_to_princess(engine: &mut Engine) {
    // Level 14 uses controller input all the way from spawn. Start the turn
    // one tile early to slide over the pressure plate and open the first gate.
    engine.set_input(InputState::RIGHT);
    for _ in 0..50 {
        engine.tick();
        if engine.kid.block_x == 7 {
            break;
        }
    }
    engine.set_input(InputState::LEFT);
    let mut rooms = vec![engine.current_room()];
    for _ in 0..220 {
        engine.tick();
        if rooms.last() != Some(&engine.current_room()) {
            rooms.push(engine.current_room());
        }
        if engine.won {
            break;
        }
    }
    engine.set_input(0);
    assert_eq!(rooms, [4, 3, 2, 1, 5]);
    assert!(engine.won && !engine.time_up);
}

#[test]
#[ignore = "requires local Apple II files (make test-assets)"]
fn continuous_level_transitions_from_new_game_to_ending() {
    let mut engine = original_engine_with_images(1..=14);
    engine.load_packed_screen("PAC.PROOM", &original_princess_room());
    engine.new_game();
    assert_eq!(engine.remaining_ticks, INITIAL_TIMER_TICKS);

    for level in 1..=14 {
        let start = engine.remaining_ticks;
        let frame = engine.game.tick_count;
        let room = if level == 7 {
            1
        } else {
            engine.levels[&level].kid_start_scrn
        };
        assert_eq!(
            (engine.current_level(), engine.current_room()),
            (level, room)
        );
        let strength = if level <= 2 { 3 } else { 4 };
        assert_eq!(
            (engine.orig_strength, engine.kid.hp, engine.kid.max_hp),
            (strength, strength, strength)
        );
        assert_eq!(engine.kid.has_sword, level != 1);
        assert_eq!(engine.level_banner_ticks > 0, level < 13);
        assert!(!engine.mover.exit_open && !engine.won && engine.kid.alive);
        assert_eq!(engine.view_mode, ViewMode::Play);

        if level == 2 {
            // Collect the life potion in room 20 to exercise MaxKidStr carry.
            stand(&mut engine, (20, 13));
            tap(&mut engine, InputState::ACTION);
            tick(&mut engine, 36);
            assert_eq!(engine.kid.max_hp, 4);
        }
        if level == 14 {
            run_to_princess(&mut engine);
        } else {
            leave_level(&mut engine, level);
        }

        let elapsed = (engine.game.tick_count - frame) as u32;
        let charged = match level {
            12 => elapsed - 1, // LoadNext1 precedes KEEPTIME in room 23.
            13 => 3,           // The fourth frame kills the Vizier and stops the clock.
            14 => 0,
            _ => elapsed,
        };
        assert_eq!(engine.remaining_ticks, start - charged, "level {level}");

        // SUBS.S uses silent extra frames without host playback.
        let cut = match level {
            1 | 11 => Some((1, 52)), // Cut 5 uses Cut 1 with this much time left.
            3 => Some((2, 52)),
            5 => Some((3, 52)),
            7 => Some((8, 110)),
            8 => Some((4, 72)),
            14 => Some((7, 74)),
            _ => None,
        };
        if let Some((cut, frames)) = cut {
            assert_eq!(
                engine.view_mode,
                ViewMode::PrincessCutscene,
                "level {level}"
            );
            assert_eq!(engine.current_cutscene(), cut);
            tick(&mut engine, frames - 1);
            assert_eq!(engine.view_mode, ViewMode::PrincessCutscene);
            engine.tick();
            assert_eq!(engine.remaining_ticks, start - charged);
        }
    }
    assert_eq!(engine.view_mode, ViewMode::TitleScreen);
    assert_eq!(engine.title.screen, TitleScreen::Epilog);
}
