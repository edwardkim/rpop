//! FRAMEADV.S FAST uses the object index and unsigned Y independently.
mod common;

use common::{flat_level, play};
use pop_core::anim::framedef::FrameDef;
use pop_core::game::character::Direction;
use pop_core::objects::FallingFloor;
use pop_core::physics::block_edge;
use pop_core::render::bgdata::{FFALLING, FLASK, FLOOR, LOOSEA, LOOSEB, LOOSED, MASKA, MIRROR};
use pop_core::render::lists::{MidCmd, MidTable};
use pop_core::video::{HiresOp, ImageTable};
use pop_core::{Engine, ViewMode};

fn scene() -> Engine {
    let mut engine = play(3, flat_level());
    for name in [
        "IMG.BGTAB1.DUN",
        "IMG.BGTAB2.DUN",
        "IMG.BGTAB1.PAL",
        "IMG.BGTAB2.PAL",
    ] {
        engine
            .image_tables
            .insert(name.to_string(), ImageTable::default());
    }
    let kid = &mut engine.kid;
    kid.frame = FrameDef::new(1, 0, 0, 0, 0);
    kid.posn = 15;
    kid.action = 0;
    kid.block_x = 5;
    kid.block_y = 0;
    kid.fchar_x = 140;
    kid.fchar_y = 55;
    kid.face = Direction::Left;
    kid.get_edges(&[]);
    let guard = &mut engine.guard;
    guard.room = 1;
    guard.char_id = 2;
    guard.frame = FrameDef::new(2, 0, 0, 0, 0);
    guard.posn = 15;
    guard.action = 0;
    guard.block_x = 5;
    guard.block_y = 0;
    guard.fchar_x = 140;
    guard.fchar_y = 55;
    guard.face = Direction::Left;
    engine
}

fn slab(column: u8, y: i16) -> FallingFloor {
    FallingFloor {
        room: 1,
        x_col: column * 4,
        y,
        vel: 3,
        row: 0,
    }
}

// Run the real room builder without advancing physics or changing the poses.
fn render(engine: &mut Engine) -> &[MidCmd] {
    engine.set_view_mode(ViewMode::Play);
    &engine.draw_lists.mid
}

fn images(engine: &mut Engine) -> Vec<u8> {
    render(engine).iter().map(|cmd| cmd.image).collect()
}

const SLAB: [u8; 4] = [
    MASKA[FLOOR as usize],
    LOOSEA[FFALLING as usize],
    LOOSED[FFALLING as usize],
    LOOSEB,
];

#[test]
fn compare_keeps_the_four_floor_sections_together_and_preserves_ties() {
    let mut engine = scene();
    for (y, kid_index) in [(54, 0), (55, 4), (56, 4)] {
        engine.mover.mobs = vec![slab(5, y)];
        let mut expected = SLAB.to_vec();
        expected.insert(kid_index, 1);
        assert_eq!(images(&mut engine), expected, "slab Y {y}");
    }
    engine.mover.mobs.clear();
    assert_eq!(images(&mut engine), [1]);
}

#[test]
fn sortlist_runs_one_reverse_pass_after_addmobs_walks_backwards() {
    let mut engine = scene();
    engine.kid.frame = FrameDef::default();
    engine.mover.mobs = vec![slab(5, 50), slab(5, 45), slab(5, 40)];
    // Initial order 40,45,50 -> 40,50,45 -> 50,40,45. No second pass.
    let ys = render(&mut engine)
        .chunks_exact(4)
        .map(|slab| slab[2].yco)
        .collect::<Vec<_>>();
    assert_eq!(ys, [50, 40, 45]);
}

#[test]
fn offscreen_then_bottom_to_top_and_left_to_right_then_impact_stars() {
    let mut engine = scene();
    engine.mover.mobs = vec![
        slab(9, 129),
        slab(0, 66),
        slab(4, 5),
        slab(8, 2),
        slab(1, 192),
        slab(0, 208),
        slab(3, 209),
    ];
    engine.kid.hit_star_ticks = 1;
    engine.guard.active = true;
    engine.guard.hit_star_ticks = 1;
    engine.guard.block_x = 7;
    engine.guard.fchar_y = 56;
    let mid = render(&mut engine);
    let ys = mid
        .iter()
        .filter(|c| c.op == HiresOp::Sta)
        .map(|c| c.yco)
        .collect::<Vec<_>>();
    // An anchor above BlockTop[1] retains its column in the top row.
    assert_eq!(ys, [208, 192, 129, 66, 5, 2]);
    let chars = mid
        .iter()
        .filter(|c| c.table == MidTable::Char(0))
        .map(|c| (c.image, c.yco))
        .collect::<Vec<_>>();
    assert_eq!(chars, [(1, 55), (2, 56), (0x41, 38), (0x41, 37)]);
}

#[test]
fn slabs_in_the_room_below_are_indexed_after_projecting_into_the_visible_room() {
    let mut engine = scene();
    engine.active_bp.as_mut().unwrap().room_links[0].down = 2;
    for y in [-18, -17, 16, 17] {
        let mut lower = slab(3, y);
        lower.room = 2;
        engine.mover.mobs.push(lower);
    }
    engine.mover.mobs.push(slab(2, 129));
    let mid = render(&mut engine);
    assert_eq!(mid.len(), 13);
    // In order: index 30 (offscreen), 22 and 23 (bottom row), then Kid.
    assert_eq!([2, 6, 10, 12].map(|i| mid[i].yco), [208, 129, 175, 55]);
}

#[test]
fn only_a_shadow_in_the_later_slot_is_exempt_from_a_swap() {
    let mut engine = scene();
    engine.guard.active = true;
    engine.mover.mobs = vec![slab(5, 40)];
    engine.kid.frame = FrameDef::default();
    for (id, first) in [(1, false), (2, true), (4, true), (24, true)] {
        engine.guard.char_id = id;
        assert_eq!(images(&mut engine)[0] == 2, first, "id {id}");
    }
    // TypeShad in the earlier slot does not force a switch on equal Y.
    engine.mover.mobs.clear();
    engine.guard.char_id = 1;
    engine.kid.frame = FrameDef::new(1, 0, 0, 0, 0);
    assert_eq!(images(&mut engine), [2, 1]);
    engine.kid.fchar_y = -1;
    assert_eq!(images(&mut engine), [1, 2], "objY is unsigned");
}

#[test]
fn indexchar_uses_the_image_edges_for_action_one_and_offsets_specific_poses() {
    let mut engine = scene();
    engine.guard.active = true;
    engine.guard.block_x = 4;
    engine.kid.fchar_y = 56;
    for (pose, moves_left) in [
        (1, false),
        (2, true),
        (3, true),
        (4, true),
        (5, false),
        (6, true),
        (7, false),
        (134, false),
        (135, true),
        (148, true),
        (149, false),
    ] {
        engine.kid.posn = pose;
        assert_eq!(images(&mut engine)[0] == 1, moves_left, "pose {pose}");
    }
    engine.kid.action = 1;
    engine.kid.left_block = 3;
    assert_eq!(images(&mut engine), [1, 2]);
    engine.kid.left_block = 6;
    assert_eq!(images(&mut engine), [2, 1]);
    engine.kid.fchar_y = 66;
    assert_eq!(images(&mut engine), [1, 2]);
}

#[test]
fn guard_uses_the_current_image_width_before_the_uniform_shift() {
    let mut engine = scene();
    engine.guard.active = true;
    engine.guard.action = 1;
    engine.guard.face = Direction::Right;
    engine.guard.block_x = 6;
    engine.guard.frame = FrameDef::new(1, 0xc0, 0, 0, 0);
    engine.guard.fchar_x = 6 * 28 + 13;
    engine.guard.guard_color = true;
    engine.kid.fchar_y = 56;
    // A 6-byte sprite covers 21 logical pixels. The unshifted left edge
    // is just inside column 4. Adding the color offset first would give 5.
    let mut bytes = vec![1, 3, 0x60, 6, 1];
    bytes.extend([0x80; 6]);
    engine.image_tables.insert(
        "IMG.CHTAB4.SKEL".into(),
        ImageTable::from_bytes(&bytes).unwrap(),
    );
    assert_eq!(render(&mut engine)[0].table, MidTable::Char(3));
}

#[test]
fn sword_uses_owner_cell_and_its_own_height() {
    let mut engine = scene();
    engine.guard.active = true;
    engine.guard.alive = true;
    engine.guard.frame = FrameDef::new(2, 1, 0, 0, 0);
    engine.guard.fchar_y = 57;
    engine.kid.fchar_y = 53;
    assert_eq!(images(&mut engine), [2, 1, 0x1d]);
    engine.guard.fchar_y = 68;
    engine.guard.block_y = 1;
    engine.kid.fchar_y = 65;
    // Sword Y=59 is above its owner's cell boundary, still in row 1.
    assert_eq!(images(&mut engine), [2, 0x1d, 1]);
}

#[test]
fn bubbles_precede_objects_in_their_own_block_only() {
    let mut engine = scene();
    let bp = engine.active_bp.as_mut().unwrap();
    bp.set_tile(1, 5, FLASK, 2);
    bp.set_tile(1, 6, FLASK, 3);
    let mid = render(&mut engine);
    assert_eq!(mid.len(), 3);
    assert_eq!(
        (mid[0].xco, mid[1].table, mid[2].xco),
        (22, MidTable::Char(0), 26)
    );
}

#[test]
fn mirror_reflection_inherits_the_last_visible_slab_index() {
    let mut engine = scene();
    engine.game.level_num = 4;
    engine.kid.room = 4;
    engine.kid.x = block_edge(4) + 18;
    engine.active_bp.as_mut().unwrap().set_tile(4, 4, MIRROR, 0);
    let mut floor = slab(6, 40);
    floor.room = 4;
    engine.mover.mobs.push(floor);
    let mid = render(&mut engine);
    assert_eq!(mid.len(), 6);
    assert_eq!((mid[0].clip.left, mid[1].clip.left), (0, 17));
    assert_eq!(mid[2].image, SLAB[0]);
}
