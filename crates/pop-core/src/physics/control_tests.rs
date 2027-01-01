use super::*;
use crate::game::level::BLUEPRINT_SIZE;

fn level() -> Blueprint {
    let mut bp = Blueprint::from_bytes(&[0; BLUEPRINT_SIZE]).unwrap();
    bp.blue_type.fill(FLOOR);
    bp
}

#[test]
fn unused_presses_survive_release_and_a_change_of_direction() {
    let mut ctrl = ControlFlags::default();
    ctrl.update_from_input(InputState::from_bits(
        InputState::LEFT | InputState::UP | InputState::ACTION,
    ));
    ctrl.update_from_input(InputState::from_bits(InputState::RIGHT | InputState::DOWN));
    assert_eq!((ctrl.raw_x, ctrl.raw_y, ctrl.btn), (1, 1, false));
    assert!(ctrl.clr_left && ctrl.clr_up);
    for _ in 0..30 {
        ctrl.update_from_input(InputState::default());
    }
    assert_eq!((ctrl.raw_x, ctrl.raw_y, ctrl.btn), (0, 0, false));
    assert!(ctrl.clr_left && ctrl.clr_right && ctrl.clr_up && ctrl.clr_down && ctrl.clr_btn);
}

#[test]
fn clearing_directions_rearms_held_keys_except_the_consumed_one() {
    let mut ctrl = ControlFlags::default();
    let held = InputState::from_bits(InputState::LEFT | InputState::UP | InputState::ACTION);
    ctrl.update_from_input(held);
    ctrl.clear_all_dirs();
    ctrl.consume_back(Direction::Right);
    assert!(!ctrl.clr_left && !ctrl.clr_up && ctrl.clr_btn);
    ctrl.update_from_input(held);
    assert!(!ctrl.clr_left && ctrl.clr_up && ctrl.clr_btn);
    ctrl.update_from_input(InputState::default());
    ctrl.update_from_input(held);
    assert!(ctrl.clr_left);
}

#[test]
fn consumed_action_waits_for_release_even_if_directions_are_reset() {
    let mut ctrl = ControlFlags::default();
    let action = InputState::from_bits(InputState::ACTION);
    ctrl.update_from_input(action);
    ctrl.consume(InputState::ACTION);
    ctrl.clear_all_dirs();
    ctrl.update_from_input(action);
    assert!(ctrl.btn && !ctrl.clr_btn);
    ctrl.update_from_input(InputState::default());
    assert!(!ctrl.btn && !ctrl.clr_btn);
    ctrl.update_from_input(action);
    assert!(ctrl.btn && ctrl.clr_btn);
}

#[test]
fn a_released_action_cannot_start_a_standing_pickup() {
    for item in [FLASK, SWORD] {
        let mut bp = level();
        let mut kid = KidState::default();
        let mut audio = AudioQueue::new();
        let mut guard = GuardState::default();
        bp.set_tile(1, 1, item, 0);
        let action = InputState::from_bits(InputState::ACTION);
        kid.ctrl.update_from_input(action);
        kid.ctrl.update_from_input(InputState::default());
        let original = (kid.x, kid.seq_ptr);
        kid.gen_ctrl(&mut bp, &mut guard, 0, &[], &mut audio);
        assert_eq!((kid.x, kid.seq_ptr), original);
        assert!(kid.ctrl.clr_btn);
        kid.ctrl.update_from_input(action);
        kid.gen_ctrl(&mut bp, &mut guard, 0, &[], &mut audio);
        assert_eq!(kid.seq_ptr, seq_entrypoint(SEQ_STOOP).unwrap());
    }
}

#[test]
fn crouching_finishes_a_pickup_with_the_original_press_and_consumes_it_once() {
    for item in [FLASK, SWORD] {
        let mut bp = level();
        let mut kid = KidState::default();
        let mut audio = AudioQueue::new();
        let mut guard = GuardState::default();
        bp.set_tile(1, 1, item, 0);
        kid.ctrl
            .update_from_input(InputState::from_bits(InputState::ACTION));
        kid.gen_ctrl(&mut bp, &mut guard, 0, &[], &mut audio);
        for _ in 0..12 {
            kid.ctrl.update_from_input(InputState::default());
        }
        kid.posn = 109;
        kid.gen_ctrl(&mut bp, &mut guard, 0, &[], &mut audio);
        assert_eq!(bp.tile(1, 1), Some((FLOOR, 0)));
        assert!(!kid.ctrl.clr_btn);
        assert_eq!(kid.has_sword, item == SWORD);
        assert_eq!(kid.pending_potion.is_some(), item == FLASK);
    }
}

#[test]
fn shadow_landing_delays_a_draw_but_does_not_prevent_turning() {
    let mut bp = level();
    for (offset, expected) in [(10, SEQ_STAND), (-1, SEQ_TURNDRAW)] {
        let mut kid = KidState {
            has_sword: true,
            x: 120,
            ..KidState::default()
        };
        let mut shadow = GuardState::default();
        shadow.spawn_special(
            1,
            1,
            kid.x + offset,
            kid.y,
            0,
            Direction::Left,
            SEQ_STAND,
            4,
            3,
        );
        shadow.action = 3;
        kid.gen_ctrl(&mut bp, &mut shadow, 2, &[], &mut AudioQueue::new());
        assert!(kid.heroic);
        assert_eq!(kid.seq_ptr, seq_entrypoint(expected).unwrap());
    }
}

fn standing_pair(
    face: Direction,
    edge_distance: i16,
    opponent_distance: i16,
) -> (KidState, GuardState) {
    // Block 4 spans 121..=134 on the center plane. Frame 15's feet are 3 px behind X.
    let x = match face {
        Direction::Left => 121 + edge_distance - 3,
        Direction::Right => 134 - edge_distance + 3,
    };
    let kid = KidState {
        x,
        face,
        has_sword: true,
        offguard: true,
        ..KidState::default()
    };
    let mut guard = GuardState::default();
    guard.active = true;
    guard.alive = true;
    guard.room = kid.room;
    guard.face = face;
    guard.x = add_dir_x(x, face, opponent_distance);
    (kid, guard)
}

#[test]
fn standing_checks_the_rear_limit_before_choosing_a_turn() {
    let mut bp = level();
    for (distance, expected) in [
        (-11, SEQ_STAND),
        (-10, SEQ_ENGARDE),
        (-7, SEQ_ENGARDE),
        (-6, SEQ_TURNDRAW),
        (-1, SEQ_TURNDRAW),
        (0, SEQ_ENGARDE),
    ] {
        let (mut kid, mut guard) = standing_pair(Direction::Left, 3, distance);
        kid.offguard = false;
        kid.gen_ctrl(&mut bp, &mut guard, 2, &[], &mut AudioQueue::new());
        assert_eq!(
            kid.seq_ptr,
            seq_entrypoint(expected).unwrap(),
            "distance {distance}"
        );
        assert_eq!(kid.heroic, expected != SEQ_STAND);
    }
}

#[test]
fn turn_at_the_edge_keeps_sword_sheathed_even_with_an_enemy_behind() {
    for face in [Direction::Left, Direction::Right] {
        for gap in [0, 1] {
            let (mut kid, guard) = standing_pair(face, gap, -5);
            kid.do_turn_or_draw(&guard, 2);
            assert_eq!(kid.seq_ptr, seq_entrypoint(SEQ_TURN).unwrap());
            assert_eq!(kid.sword_drawn, 0);
            assert!(kid.offguard);
        }
    }
}

#[test]
fn turn_draws_with_two_pixels_of_footing_and_an_enemy_one_pixel_behind() {
    for face in [Direction::Left, Direction::Right] {
        let (mut kid, guard) = standing_pair(face, 2, -1);
        kid.do_turn_or_draw(&guard, 2);
        assert_eq!(kid.seq_ptr, seq_entrypoint(SEQ_TURNDRAW).unwrap());
        assert_eq!(kid.sword_drawn, 2);
        assert!(!kid.offguard);
        assert!(!kid.heroic);
    }
}

#[test]
fn turn_draw_requires_a_sword_and_an_alerted_enemy_strictly_behind() {
    for (has_sword, alert, distance) in [(false, 2, -5), (true, 1, -5), (true, 2, 0), (true, 2, 1)]
    {
        let (mut kid, guard) = standing_pair(Direction::Right, 7, distance);
        kid.has_sword = has_sword;
        kid.do_turn_or_draw(&guard, alert);
        assert_eq!(kid.seq_ptr, seq_entrypoint(SEQ_TURN).unwrap());
        assert_eq!(kid.sword_drawn, 0);
    }
}
