//! SETUPKID, SETUPSHAD and CROPCHAR with synthetic rooms and sprite data.

use pop_core::anim::framedef::FrameDef;
use pop_core::combat::GuardState;
use pop_core::game::character::Direction::{Left, Right};
use pop_core::game::level::{BLUEPRINT_SIZE, Blueprint};
use pop_core::physics::{KidState, block_edge};
use pop_core::render::bgdata::{BLOCK, DOOR, EXIT, FLOOR, MIRROR, PANELWIF, PANELWOF, SPACE};
use pop_core::render::{DrawLists, build_room_sure};
use pop_core::video::{ClipRect, HgrPage, ImageTable, PeelBuffer};

fn empty_room() -> Blueprint {
    Blueprint::from_bytes(&[0; BLUEPRINT_SIZE]).unwrap()
}

fn jumper() -> KidState {
    let mut kid = KidState::default();
    kid.face = Left;
    kid.x = block_edge(4) + 10;
    kid.y = 95;
    kid.block_y = 1;
    kid.setup_char();
    kid.get_edges(&[]);
    assert_eq!(
        (kid.top_ej, kid.top_block, kid.left_block, kid.right_block),
        (60, 0, 4, 5)
    );
    kid
}

#[test]
fn both_head_tiles_must_be_solid_except_for_two_ceiling_touch_poses() {
    let mut bp = empty_room();
    let mut kid = jumper();
    bp.set_tile(1, 14, FLOOR, 0);
    bp.set_tile(1, 15, FLOOR, 0);
    for (left, right, action, posn, top) in [
        (SPACE, SPACE, 0, 15, 0),
        (BLOCK, FLOOR, 0, 15, 66),
        (FLOOR, BLOCK, 0, 15, 66),
        (PANELWOF, FLOOR, 0, 15, 0),
        (FLOOR, SPACE, 0, 79, 66),
        (FLOOR, SPACE, 0, 80, 0),
        (FLOOR, SPACE, 0, 81, 66),
        (SPACE, FLOOR, 0, 81, 0),
        (FLOOR, SPACE, 1, 79, 0),
        (FLOOR, FLOOR, 1, 79, 66),
    ] {
        bp.set_tile(1, 4, left, 0);
        bp.set_tile(1, 5, right, 0);
        kid.posn = posn;
        kid.action = action;
        assert_eq!(
            kid.compute_crop_rect(&bp).top,
            top,
            "{left}, {right}, {action}, {posn}"
        );
    }
}

#[test]
fn ceiling_height_tests_are_strict_and_the_first_row_bypasses_them() {
    let mut bp = empty_room();
    bp.set_tile(1, 4, FLOOR, 0);
    bp.set_tile(1, 5, FLOOR, 0);
    let mut kid = jumper();
    for (y, top_edge, expected) in [(95, 51, 0), (95, 52, 66), (66, 60, 0), (67, 60, 66)] {
        kid.fchar_y = y;
        kid.top_ej = top_edge;
        assert_eq!(kid.compute_crop_rect(&bp).top, expected);
    }
    kid.block_y = 0;
    kid.fchar_y = 2;
    kid.get_edges(&[]);
    bp.room_links[0].up = 2;
    assert_eq!(kid.compute_crop_rect(&bp).top, 0);
    bp.set_tile(2, 24, BLOCK, 0);
    bp.set_tile(2, 25, FLOOR, 0);
    assert_eq!(kid.compute_crop_rect(&bp).top, 3);
    kid.block_y = -1;
    assert_eq!(kid.compute_crop_rect(&bp).top, 0);
    kid.fchar_y = 227;
    kid.get_edges(&[]);
    assert_eq!((kid.top_ej, kid.top_block), (0, -1));
}

#[test]
fn quickfg_expands_only_the_sword_side_and_the_sword_inherits_the_crop() {
    let mut bp = empty_room();
    let mut kid = jumper();
    bp.set_tile(1, 4, FLOOR, 0);
    bp.set_tile(1, 5, FLOOR, 0);
    kid.sword_drawn = 2;
    assert_eq!(kid.compute_crop_rect(&bp).top, 0);
    bp.set_tile(1, 3, BLOCK, 0);
    let mut lists = DrawLists::new();
    kid.push_to_draw_lists(&bp, false, &mut lists);
    assert_eq!(lists.mid[0].clip.top, 66);
    assert_eq!(lists.mid[0].clip, lists.mid[1].clip);
    kid.face = Right;
    assert_eq!(kid.compute_crop_rect(&bp).top, 0);
    bp.set_tile(1, 6, FLOOR, 0);
    assert_eq!(kid.compute_crop_rect(&bp).top, 66);
}

#[test]
fn stairs_use_the_rendered_door_height_and_return_before_side_clipping() {
    let mut bp = empty_room();
    let mut kid = jumper();
    bp.set_tile(1, 5, BLOCK, 0);
    bp.set_tile(1, 15, BLOCK, 0);
    let mut lists = DrawLists::new();
    for (row, spec, expected) in [(1, 120, 83), (1, 123, 83), (1, 124, 82), (2, 172, 133)] {
        bp.set_tile(1, 14, SPACE, 0);
        bp.set_tile(1, row * 10 + 4, EXIT, spec);
        kid.block_y = row as i16;
        kid.fchar_y = if row == 1 { 95 } else { 158 };
        build_room_sure(&bp, 1, 1, false, 0, &mut lists);
        let door = lists.back.iter().find(|cmd| cmd.coded_img == DOOR).unwrap();
        assert_eq!(i16::from(door.yco) + 2, expected);
        for posn in 224..=228 {
            kid.posn = posn;
            let clip = kid.compute_crop_rect(&bp);
            assert_eq!((clip.top, clip.right), (expected, 40));
        }
    }
}

#[test]
fn only_the_last_door_drawn_in_the_room_supplies_the_stair_mask() {
    let mut bp = empty_room();
    let mut kid = jumper();
    kid.posn = 224;
    // Skip an exit above the usable playfield and one too close to the right edge.
    bp.set_tile(1, 4, EXIT, 120);
    bp.set_tile(1, 18, EXIT, 120);
    assert_eq!(kid.compute_crop_rect(&bp).top, 0);
    // Column zero receives the exit from the room to the left.
    bp.room_links[0].left = 2;
    bp.set_tile(2, 19, EXIT, 128);
    assert_eq!(kid.compute_crop_rect(&bp).top, 81);
    // SURE walks upwards, then rightwards within each row.
    bp.set_tile(1, 23, EXIT, 152);
    bp.set_tile(1, 13, EXIT, 132);
    bp.set_tile(1, 17, EXIT, 144);
    assert_eq!(kid.compute_crop_rect(&bp).top, 77);
}

#[test]
fn missing_or_too_low_doors_and_other_poses_fall_through_to_normal_clipping() {
    let mut bp = empty_room();
    let mut kid = jumper();
    bp.set_tile(1, 4, FLOOR, 0);
    bp.set_tile(1, 5, BLOCK, 0);
    bp.set_tile(1, 15, BLOCK, 0);
    for (tile, spec, posn) in [
        (SPACE, 0, 224),
        (EXIT, 72, 224),
        (EXIT, 120, 223),
        (EXIT, 120, 229),
    ] {
        bp.set_tile(1, 14, tile, spec);
        kid.posn = posn;
        let clip = kid.compute_crop_rect(&bp);
        assert_eq!((clip.top, clip.right), (66, 20));
    }
}

#[test]
fn panels_and_walls_check_different_collision_edges_and_require_head_coverage() {
    let mut bp = empty_room();
    let mut kid = jumper();
    bp.set_tile(1, 14, PANELWOF, 0);
    assert_eq!(kid.compute_crop_rect(&bp).right, 40);
    bp.set_tile(1, 4, PANELWIF, 0);
    assert_eq!(kid.compute_crop_rect(&bp).right, 20);
    bp.set_tile(1, 4, SPACE, 0);
    kid.face = Right;
    kid.action = 2;
    assert_eq!(kid.compute_crop_rect(&bp).right, 20);
    bp.set_tile(1, 14, SPACE, 0);
    bp.set_tile(1, 15, BLOCK, 0);
    assert_eq!(kid.compute_crop_rect(&bp).right, 40);
    bp.set_tile(1, 5, BLOCK, 0);
    assert_eq!(kid.compute_crop_rect(&bp).right, 20);
    kid.cd_right_ej = block_edge(5) - 1;
    assert_eq!(kid.compute_crop_rect(&bp).right, 40);
    kid.cd_right_ej = block_edge(10);
    assert_eq!(kid.compute_crop_rect(&bp).right, 40);
}

fn sprite(width: u8, height: u8) -> ImageTable {
    let mut bytes = vec![1, 3, 0x60, width, height];
    bytes.resize(5 + usize::from(width) * usize::from(height), 0xaa);
    ImageTable::from_bytes(&bytes).unwrap()
}

#[test]
fn shadow_and_sword_are_clipped_at_byte_17_after_the_normal_guard_crop() {
    let mut bp = empty_room();
    let mut guard = GuardState::default();
    guard.active = true;
    guard.alive = true;
    guard.char_id = 1;
    guard.room = 4;
    guard.block_y = 1;
    guard.frame = FrameDef::new(1, 9, 0, 0, 0);
    guard.fchar_x = 16 * 7;
    guard.fchar_y = 95;
    bp.set_tile(4, 4, FLOOR, 0);
    bp.set_tile(4, 5, FLOOR, 0);
    let mut lists = DrawLists::new();
    let table = sprite(4, 36);
    guard.push_to_draw_lists_with_tables(&bp, 4, &[Some(&table)], &mut lists);
    assert_eq!(
        lists.mid[0].clip,
        ClipRect {
            left: 17,
            top: 66,
            ..ClipRect::FULL_SCREEN
        }
    );
    assert_eq!(lists.mid[1].clip, lists.mid[0].clip);

    let mut page = HgrPage::new();
    let empty = ImageTable::default();
    lists.draw_all(
        &mut page,
        &mut PeelBuffer::new(),
        &empty,
        &empty,
        &[Some(&table)],
    );
    assert_eq!(page.read_byte(16, 66), 0x80);
    assert_eq!(page.read_byte(17, 65), 0x80);
    assert_ne!(page.read_byte(17, 66), 0x80);

    // Width controls the second ceiling column, and a taller sprite can clear the floor.
    bp.set_tile(4, 5, SPACE, 0);
    for (width, height, top) in [(4, 36, 0), (2, 36, 66), (2, 45, 0)] {
        let table = sprite(width, height);
        lists.clear();
        guard.push_to_draw_lists_with_tables(&bp, 4, &[Some(&table)], &mut lists);
        assert_eq!(lists.mid[0].clip.top, top);
    }
}

#[test]
fn the_mirror_left_edge_is_specific_to_the_level_four_shadow_and_reflection() {
    let mut bp = empty_room();
    let mut guard = GuardState::default();
    guard.active = true;
    guard.fchar_x = 16 * 7;
    let mut lists = DrawLists::new();
    for (level, room, id, left) in [(4, 4, 1, 17), (4, 5, 1, 0), (4, 4, 2, 0), (12, 4, 1, 0)] {
        guard.room = room;
        guard.char_id = id;
        lists.clear();
        guard.push_to_draw_lists(&bp, level, &mut lists);
        assert_eq!((lists.mid[0].clip.left, lists.mid[0].clip.top), (left, 0));
    }
    bp.set_tile(4, 4, MIRROR, 0);
    let mut kid = KidState::default();
    kid.room = 4;
    kid.x = block_edge(4) + 18;
    lists.clear();
    kid.push_mirror_reflection(&bp, &mut lists);
    assert_eq!((lists.mid[0].clip.left, lists.mid[0].clip.top), (17, 3));
    lists.clear();
    kid.fchar_y = 3;
    kid.push_mirror_reflection(&bp, &mut lists);
    assert!(lists.mid.is_empty());
}
