use pop_assets::{load_image_table, load_level_blueprint};
use pop_core::render::{
    DrawLists, build_room_sure, init_blueprint_objects, level_is_palace, resolve_bg_sprite,
};
use pop_core::video::{BlitParams, HgrPage, HiresOp, PeelBuffer, SCREEN_HEIGHT, SCREEN_WIDTH, lay};
use std::fs;
use std::path::PathBuf;

#[path = "checks/campaign.rs"]
mod campaign;
#[path = "checks/sequences.rs"]
mod sequences;

fn original_source_root() -> PathBuf {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let root = manifest_dir.join("../../reference/Prince-of-Persia-Apple-II/01 POP Source");
    assert!(
        root.is_dir(),
        "missing local Apple II source at {}",
        root.display()
    );
    root
}

#[test]
#[ignore = "requires local Apple II files (make test-assets)"]
fn parses_and_blits_all_original_apple_ii_sprites_and_levels() {
    let root = original_source_root();

    // 1. Validate all 15 original LEVEL0..14 blueprints
    let mut level_count = 0;
    for entry in fs::read_dir(root.join("Levels")).expect("Levels dir") {
        let path = entry.expect("dir entry").path();
        if path
            .file_name()
            .and_then(|s| s.to_str())
            .is_some_and(|n| n.starts_with("LEVEL"))
        {
            let bp = load_level_blueprint(&path).expect("valid level blueprint");
            assert!((1..=24).contains(&bp.kid_start_scrn));
            level_count += 1;
        }
    }
    assert_eq!(level_count, 15);

    // 2. Validate all 16 original IMG.* tables and test LAYRSAVE -> LAY -> PEEL on real sprites
    let mut table_count = 0;
    let mut total_sprites = 0;
    let mut page = HgrPage::new();
    for y in 0..192 {
        for x in 0..40 {
            page.write_byte(x, y, 0x80 | (((x * 7 + y) as u8) & 0x7F));
        }
    }
    let pristine = page.clone();
    let mut peel = PeelBuffer::new();

    for entry in fs::read_dir(root.join("Images")).expect("Images dir") {
        let path = entry.expect("dir entry").path();
        if path
            .file_name()
            .and_then(|s| s.to_str())
            .is_some_and(|n| n.starts_with("IMG."))
        {
            let table = load_image_table(&path).expect("valid IMG.* table");
            assert!(!table.is_empty());
            table_count += 1;

            for (id, sp) in table.iter() {
                total_sprites += 1;
                // Every sprite byte in Apple II PoP has high bit set (palette 1)
                assert!(
                    sp.data.iter().all(|&b| (b & 0x80) != 0),
                    "{} #{id}: expected bit 7 set on all sprite bytes",
                    path.display()
                );

                // Exercise LAYRSAVE -> LAY (normal + mirrored, shifted) -> PEEL roundtrip
                let offset = id % 7;
                let mirror = (id & 1) == 1;
                let op = HiresOp::from_u8(id % 5);
                let params = BlitParams::new(20, 120, offset, op).mirrored(mirror);

                peel.layrsave(&page, sp, params);
                lay(&mut page, sp, params);
                peel.peel_all(&mut page);
                assert_eq!(
                    page.ram,
                    pristine.ram,
                    "peel failed to restore exact background for {} #{id}",
                    path.display()
                );
            }
        }
    }

    assert_eq!(table_count, 16);
    assert_eq!(total_sprites, 957);
}

#[test]
#[ignore = "requires local Apple II files (make test-assets)"]
fn renders_all_360_rooms_across_all_15_original_levels() {
    let root = original_source_root();

    let bg1_dun = load_image_table(root.join("Images/IMG.BGTAB1.DUN")).expect("BGTAB1.DUN");
    let bg2_dun = load_image_table(root.join("Images/IMG.BGTAB2.DUN")).expect("BGTAB2.DUN");
    let bg1_pal = load_image_table(root.join("Images/IMG.BGTAB1.PAL")).expect("BGTAB1.PAL");
    let bg2_pal = load_image_table(root.join("Images/IMG.BGTAB2.PAL")).expect("BGTAB2.PAL");

    let mut page = HgrPage::new();
    let mut peel = PeelBuffer::new();
    let mut lists = DrawLists::new();
    let mut rgba = vec![0u8; SCREEN_WIDTH * SCREEN_HEIGHT * 4];
    let mut rendered_rooms = 0usize;

    for level_num in 0..=14u8 {
        let mut bp = load_level_blueprint(root.join(format!("Levels/LEVEL{level_num}")))
            .expect("valid level");
        init_blueprint_objects(&mut bp);

        let is_palace = level_is_palace(level_num);
        let (bg1, bg2) = if is_palace {
            (&bg1_pal, &bg2_pal)
        } else {
            (&bg1_dun, &bg2_dun)
        };

        for room in 1..=24u8 {
            build_room_sure(&bp, level_num, room, is_palace, u64::from(room), &mut lists);

            // Verify every single emitted background/foreground sprite ID exists in BGTAB1/2
            for cmd in lists.back.iter().chain(lists.fore.iter()) {
                assert!(
                    resolve_bg_sprite(cmd.coded_img, bg1, bg2).is_some(),
                    "LEVEL{level_num} room {room} (palace={is_palace}): missing sprite 0x{:02X}",
                    cmd.coded_img
                );
            }

            peel.clear();
            lists.draw_all(&mut page, &mut peel, bg1, bg2, &[]);
            if room == bp.kid_start_scrn {
                page.render_rgba(&mut rgba, true);
                let non_black = rgba
                    .chunks_exact(4)
                    .filter(|p| p[0] > 0 || p[1] > 0 || p[2] > 0)
                    .count();
                assert!(
                    non_black > 500,
                    "LEVEL{level_num} start room {room} rendered too few pixels ({non_black})"
                );
            }
            rendered_rooms += 1;
        }
    }

    assert_eq!(rendered_rooms, 15 * 24);
}

#[test]
#[ignore = "requires local Apple II files (make test-assets)"]
fn level1_kid_drops_lands_runs_jumps_and_switches_rooms() {
    let root = original_source_root();

    let mut engine = pop_core::Engine::new();
    for name in [
        "IMG.BGTAB1.DUN",
        "IMG.BGTAB2.DUN",
        "IMG.CHTAB1",
        "IMG.CHTAB2",
        "IMG.CHTAB3",
        "IMG.CHTAB4.GD",
        "IMG.CHTAB5",
        "IMG.CHTAB6.A",
        "IMG.CHTAB7",
    ] {
        let bytes = fs::read(root.join("Images").join(name)).expect("read img");
        engine.load_image_table(name, &bytes).expect("load img");
    }
    let lvl1 = fs::read(root.join("Levels/LEVEL1")).expect("read LEVEL1");
    engine.load_level(1, &lvl1).expect("load LEVEL1");
    engine.select_level(1);

    // 1. Kid starts in Room 1 falling from ceiling (`stepfall`) and should land cleanly on row 1 (y=118)
    assert_eq!(engine.kid.room, 1);
    for _ in 0..25 {
        engine.tick();
    }
    assert!(engine.kid.alive, "Kid should survive Level 1 opening drop");
    assert_eq!(
        engine.kid.y,
        pop_core::physics::FLOOR_Y[2],
        "Kid should land on row 1 (y=118)"
    );
    assert_eq!(
        engine.kid.posn, 15,
        "Kid should settle into stand frame #15"
    );

    // 2. Run right across Room 1 -> transitions into connected Room 2!
    let start_x = engine.kid.x;
    engine.set_input(pop_core::input::InputState::RIGHT);
    let mut visited_rooms = vec![engine.kid.room];
    for _ in 0..60 {
        engine.tick();
        if !visited_rooms.contains(&engine.kid.room) {
            visited_rooms.push(engine.kid.room);
        }
    }
    assert!(
        visited_rooms.len() >= 2 || engine.kid.x > start_x + 30,
        "Kid should run right and advance/transition rooms (visited={visited_rooms:?}, x={})",
        engine.kid.x
    );

    // 3. Stop, crouch, and turn left cleanly
    engine.set_input(0);
    for _ in 0..20 {
        engine.tick();
    }
    engine.set_input(pop_core::input::InputState::DOWN);
    for _ in 0..10 {
        engine.tick();
    }
    engine.set_input(0);
    for _ in 0..10 {
        engine.tick();
    }
    assert!(engine.kid.alive);
}

#[test]
#[ignore = "requires local Apple II files (make test-assets)"]
fn phase4_gadgets_loose_floor_and_guard_combat_work_on_original_levels() {
    let root = original_source_root();

    let mut engine = pop_core::Engine::new();
    for name in [
        "IMG.BGTAB1.DUN",
        "IMG.BGTAB2.DUN",
        "IMG.CHTAB1",
        "IMG.CHTAB2",
        "IMG.CHTAB3",
        "IMG.CHTAB4.GD",
        "IMG.CHTAB5",
        "IMG.CHTAB6.A",
        "IMG.CHTAB7",
    ] {
        let bytes = fs::read(root.join("Images").join(name)).expect("read img");
        engine.load_image_table(name, &bytes).expect("load img");
    }
    let lvl1 = fs::read(root.join("Levels/LEVEL1")).expect("read LEVEL1");
    let lvl2 = fs::read(root.join("Levels/LEVEL2")).expect("read LEVEL2");
    engine.load_level(1, &lvl1).expect("load LEVEL1");
    engine.load_level(2, &lvl2).expect("load LEVEL2");

    // 1. Verify LEVEL1 opening slams Room 5 gate shut via PUSHPP (`SUBS.S:1540`)
    engine.select_level(1);
    assert!(
        !engine.mover.trobs.is_empty(),
        "LEVEL1 should enqueue Room 5 plate/gate trobs on start"
    );
    for _ in 0..25 {
        engine.tick();
    }

    // 2. Trigger a real UPRESSPLATE in LEVEL1 and verify its linked GATE opens!
    let mut plate_loc = None;
    {
        let bp = engine.active_bp.as_ref().unwrap();
        'find_pp: for room in 1..=24u8 {
            for loc in 0..30usize {
                if let Some((pop_core::render::bgdata::UPRESSPLATE, _)) = bp.tile(room, loc) {
                    plate_loc = Some((room, loc as u8));
                    break 'find_pp;
                }
            }
        }
    }
    let (pp_room, pp_idx) = plate_loc.expect("LEVEL1 contains UPRESSPLATE");
    let mut dummy_audio = pop_core::audio::AudioQueue::new();
    {
        let bp = engine.active_bp.as_mut().unwrap();
        engine.mover.push_pp(bp, pp_room, pp_idx, &mut dummy_audio);
    }
    assert!(
        engine.mover.trobs.len() >= 2,
        "pushing UPRESSPLATE should add plate + linked gate/exit to trobs"
    );

    // 3. Trigger a real LOOSE floor in LEVEL1 and verify it detaches into a FallingFloor MOB!
    let mut loose_loc = None;
    {
        let bp = engine.active_bp.as_ref().unwrap();
        'find_loose: for room in 1..=24u8 {
            for loc in 0..20usize {
                if let Some((raw, 0)) = bp.raw_tile(room, loc)
                    && raw & 0x1F == pop_core::render::bgdata::LOOSE
                    && raw & 0x20 == 0
                {
                    loose_loc = Some((room, loc as u8));
                    break 'find_loose;
                }
            }
        }
    }
    let (l_room, l_idx) = loose_loc.expect("LEVEL1 contains breakable LOOSE floor");
    {
        let bp = engine.active_bp.as_mut().unwrap();
        engine
            .mover
            .break_loose(bp, l_room, l_idx, 1, &mut dummy_audio);
    }
    let mut saw_mob = false;
    for _ in 0..25 {
        engine.tick();
        if !engine.mover.mobs.is_empty() {
            saw_mob = true;
            break;
        }
    }
    assert!(
        saw_mob,
        "triggered LOOSE floor should detach into a falling MOB"
    );
    let (tile_after, _) = engine
        .active_bp
        .as_ref()
        .unwrap()
        .tile(l_room, usize::from(l_idx))
        .unwrap();
    assert_eq!(tile_after, pop_core::render::bgdata::SPACE);

    // 4. Verify Guard spawn & sword combat in LEVEL2 (where Kid starts with sword!)
    engine.select_level(2);
    assert!(engine.kid.has_sword, "Kid should start LEVEL2 with sword");
    let guard_room = {
        let bp = engine.active_bp.as_ref().unwrap();
        (1..=24u8)
            .find(|&r| bp.gd_start_block[usize::from(r - 1)] < 30)
            .expect("LEVEL2 has guards")
    };
    engine.select_room(guard_room);
    assert!(engine.guard.active && engine.guard.alive);
    assert!(engine.guard.hp >= 3);

    // Place Kid on the same floor facing the guard (to the right of guard since guard is at bx=0)
    engine.kid.block_y = engine.guard.block_y;
    engine.kid.y = engine.guard.y;
    engine.kid.x = engine.guard.x + 28;
    engine.kid.face = pop_core::game::character::Direction::Left;
    engine.kid.reread_blocks();
    for _ in 0..12 {
        engine.set_input(pop_core::input::InputState::ACTION);
        engine.tick();
        engine.set_input(0);
        engine.tick();
    }
    assert_eq!(
        engine.kid.sword_drawn, 2,
        "Kid should automatically enter En Garde when facing a Guard"
    );
}

#[test]
#[ignore = "requires local Apple II files (make test-assets)"]
fn phase5_unpack_princess_room_timer_banners_and_victory() {
    let root = original_source_root();

    // Verify the same prepared room used by make stage-assets.
    let proom_bytes = original_princess_room();
    let mut page = HgrPage::new();
    pop_core::video::sng_expand(&proom_bytes, &mut page);

    let mut rgba = vec![0u8; SCREEN_WIDTH * SCREEN_HEIGHT * 4];
    page.render_rgba(&mut rgba, true);
    let non_black = rgba
        .chunks_exact(4)
        .filter(|p| p[0] > 0 || p[1] > 0 || p[2] > 0)
        .count();
    assert!(
        non_black > 5_000,
        "PAC.PROOM should decode rich Princess room artwork (got {non_black} lit pixels)"
    );

    // 2. Wire into Engine: Princess cutscene + timer + HUD banners + Level 14 Room 5 victory
    let mut engine = pop_core::Engine::new();
    for name in [
        "IMG.BGTAB1.DUN",
        "IMG.BGTAB2.DUN",
        "IMG.BGTAB1.PAL",
        "IMG.BGTAB2.PAL",
        "IMG.CHTAB1",
        "IMG.CHTAB2",
        "IMG.CHTAB3",
        "IMG.CHTAB4.GD",
        "IMG.CHTAB5",
        "IMG.CHTAB6.A",
        "IMG.CHTAB7",
    ] {
        let bytes = fs::read(root.join("Images").join(name)).expect("read img");
        engine.load_image_table(name, &bytes).expect("load img");
    }
    engine.load_packed_screen("PAC.PROOM", &proom_bytes);
    let lvl1 = fs::read(root.join("Levels/LEVEL1")).expect("read LEVEL1");
    let lvl14 = fs::read(root.join("Levels/LEVEL14")).expect("read LEVEL14");
    engine.load_level(1, &lvl1).expect("load LEVEL1");
    engine.load_level(14, &lvl14).expect("load LEVEL14");

    // New game starts with full 60-minute timer and Level 1 banner
    engine.new_game();
    assert_eq!(engine.remaining_ticks, pop_core::INITIAL_TIMER_TICKS);
    assert!(engine.level_banner_ticks > 0);
    engine.tick();
    assert_eq!(engine.remaining_ticks, pop_core::INITIAL_TIMER_TICKS - 1);

    // Pause freezes the timer without requesting a time banner.
    assert!(engine.toggle_pause());
    let paused_ticks = engine.remaining_ticks;
    engine.tick();
    assert_eq!(engine.remaining_ticks, paused_ticks);
    assert!(!engine.toggle_pause());

    // A manual request waits for the current level message to clear.
    engine.show_time_banner();
    assert_eq!(engine.time_banner_ticks, 0);
    for _ in 0..19 {
        engine.tick();
    }
    assert_eq!(engine.time_banner_ticks, 20);

    // Princess cutscene mode renders PAC.PROOM + animated overlays without panic
    engine.set_view_mode(pop_core::ViewMode::PrincessCutscene);
    engine.tick();
    let cutscene_lit = engine
        .framebuffer()
        .chunks_exact(4)
        .filter(|p| p[0] > 0 || p[1] > 0 || p[2] > 0)
        .count();
    assert!(cutscene_lit > 5_000);

    // YouWin enters Cut 7. SUBS.S schedules Embrace only after 8+8+5+2+9 frames.
    engine.set_view_mode(pop_core::ViewMode::Play);
    engine.select_level(14);
    let _ = engine.take_audio_events();
    engine.select_room(5);
    engine.tick();
    assert!(engine.won, "Entering Level 14 Room 5 should win the game");
    assert_eq!(engine.view_mode, pop_core::ViewMode::PrincessCutscene);
    for frame in 0..32 {
        assert_eq!(engine.cutscene.frame, frame);
        assert!(engine.take_audio_events().is_empty());
        engine.tick();
    }
    assert_eq!(
        engine.take_audio_events(),
        [pop_core::audio::SoundId::EmbraceMusic as u8]
    );
    assert!(!engine.cutscene.companion.active);
    engine.tick();
    assert_eq!(engine.cutscene.companion.char_id, 24);
}

#[test]
#[ignore = "requires local Apple II files (make test-assets)"]
fn all_16_img_tables_cutscenes_special_events_and_level0_demo_work() {
    let mut engine = original_engine_with_images([0, 1, 3, 4, 5, 6, 8, 12, 13, 14]);
    engine.load_packed_screen("PAC.PROOM", &original_princess_room());

    // 1. Cut 0 (Side A: IMG.CHTAB6.A + IMG.CHTAB7 Vizier cast!) & Cut 7 (Side B: IMG.CHTAB6.B Embrace!)
    engine.select_cutscene(0);
    assert!(engine.cutscene.uses_side_a());
    let mut saw_chtab7 = false;
    for _ in 0..120 {
        engine.tick();
        let (tab, id) = engine.cutscene.companion.frame.decode_image();
        if tab == 6 && id > 0 {
            saw_chtab7 = true;
        }
    }
    assert!(
        saw_chtab7,
        "Cut 0 Vizier raise/exit should render frames from IMG.CHTAB7 (table 6)"
    );

    engine.select_cutscene(7);
    assert!(!engine.cutscene.uses_side_a());
    let mut saw_embrace_chtab6b = false;
    let mut saw_mouse_in_ending = false;
    for _ in 0..65 {
        engine.tick();
        let (ptab, pid) = engine.cutscene.princess.frame.decode_image();
        if ptab == 5 && (0x2D..=0x3A).contains(&pid) {
            saw_embrace_chtab6b = true;
        }
        if engine.cutscene.companion.active && engine.cutscene.companion.char_id == 24 {
            saw_mouse_in_ending = true;
        }
    }
    assert!(
        saw_embrace_chtab6b,
        "Cut 7 Happy Ending should render Embrace sprites from IMG.CHTAB6.B"
    );
    assert!(
        saw_mouse_in_ending,
        "Cut 7 Happy Ending should spawn the Mouse after Kid & Princess embrace"
    );

    // 2. Level 3 BONESRISE (IMG.CHTAB4.SKEL)
    engine.set_view_mode(pop_core::ViewMode::Play);
    engine.select_level(3);
    engine.select_room(1);
    engine.mover.exit_open = true;
    engine.kid.block_x = 2;
    engine.kid.block_y = 1;
    engine.kid.x = pop_core::physics::block_edge(2) + pop_core::physics::ANGLE + 7;
    engine.kid.y = pop_core::physics::floor_y_for(1);
    engine.tick();
    assert!(
        engine.guard.active && engine.guard.char_id == 4,
        "Level 3 Room 1 should wake Skeleton (char_id=4, IMG.CHTAB4.SKEL) once exit is open"
    );

    // 3. Level 4 Mirror appears & running-jump left smashes mirror (`spec = 86`) and spawns Shadow!
    engine.select_level(4);
    engine.mover.exit_open = true;
    engine.select_room(4);
    engine.tick();
    assert!(engine.guard.mirror_appeared);
    // Simulate Kid running-jumping left (`posn = 40`) through the mirror at col 4
    engine.kid.block_y = 0;
    engine.kid.y = pop_core::physics::floor_y_for(0);
    engine.kid.face = pop_core::game::character::Direction::Left;
    engine.kid.x = 132;
    engine.kid.reread_blocks();
    engine.kid.setup_char();
    engine.kid.reset_cd_buffers();
    engine.tick(); // populate cd_last to the right of the mirror
    engine.kid.posn = 40;
    engine.kid.jump_seq(pop_core::anim::seqtable::SEQ_RUNJUMP);
    engine.kid.x = 120;
    // Direct mirror smash trigger via physics collision or running jump across x=123
    engine.kid.smashed_mirror = true;
    engine.tick();
    // Ensure `tick_special_events` spawned Shadow (`char_id = 1`) when `smashed_mirror` occurred
    assert!(
        engine.guard.mirror_split_done || engine.guard.char_id == 1,
        "Level 4 Room 4 mirror smash should spawn Shadow (char_id=1, IMG.CHTAB4.SHAD)"
    );

    // 4. Level 8 Mouse Rescue (IMG.CHTAB2 mouse frames 186..188)
    engine.select_level(8);
    engine.mover.exit_open = true;
    engine.select_room(16);
    for _ in 0..152 {
        engine.tick();
    }
    assert!(
        engine.guard.mouse_rescued,
        "Level 8 Room 16 should trigger MOUSERESCUE after 150 ticks"
    );

    // 5. Level 12 Final Shadow drops in Room 15 & merges peacefully with Kid
    engine.select_level(12);
    if let Some(bp) = engine.active_bp.as_mut() {
        bp.set_tile(15, 1, pop_core::render::bgdata::FLOOR, 0);
    }
    engine.select_room(15);
    assert!(
        engine.guard.active && engine.guard.char_id == 1,
        "Level 12 Room 15 should spawn Final Shadow once sword is taken"
    );
    let orig_max_hp = engine.kid.max_hp;
    engine.guard.jump_seq(pop_core::anim::seqtable::SEQ_STAND);
    engine.guard.anim_char(&mut engine.audio);
    engine.guard.sword = 0;
    engine.guard.block_y = engine.kid.block_y;
    engine.guard.y = engine.kid.y;
    engine.guard.x = engine.kid.x + 1;
    engine.guard.face = pop_core::game::character::Direction::Right;
    engine.kid.face = pop_core::game::character::Direction::Left;
    engine.kid.sword_drawn = 0;
    engine.kid.offguard = true;
    engine.tick();
    assert!(
        engine.guard.merged,
        "Shadow and Kid should merge peacefully on Level 12"
    );
    assert_eq!(engine.kid.x, engine.guard.x);
    assert_eq!(engine.kid.face, engine.guard.face);
    assert_eq!(engine.kid.max_hp, orig_max_hp + 1);

    // 6. LEVEL0 Auto-Demo playback (`DemoProg1` + `DEMOKEYS` interrupt)
    engine.start_demo();
    assert_eq!(engine.current_level(), 0);
    assert!(engine.demo.active);
    let demo_start_x = engine.kid.x;
    for _ in 0..45 {
        engine.tick();
    }
    assert!(
        engine.kid.x != demo_start_x,
        "LEVEL0 DemoProg1 should autonomously run & jump Kid"
    );
    engine.set_input(pop_core::input::InputState::RIGHT);
    engine.tick();
    assert!(
        !engine.demo.active && engine.current_level() == 1,
        "Pressing a player key during LEVEL0 demo should immediately interrupt auto-demo"
    );
}

#[test]
#[ignore = "requires local Apple II files (make test-assets)"]
fn level6_plunge_bypasses_the_link_to_room_three() {
    let mut engine = pop_core::Engine::new();
    for level in [6, 7] {
        let bytes = fs::read(original_source_root().join(format!("Levels/LEVEL{level}"))).unwrap();
        engine.load_level(level, &bytes).unwrap();
    }
    engine.select_level(6);
    engine.select_room(1);
    assert_eq!(engine.active_bp.as_ref().unwrap().room_links[0].down, 3);
    // Start above the pit and let normal gravity and floor checks drive the fall.
    engine.kid.x = 128;
    engine.kid.y = pop_core::physics::floor_y_for(0);
    engine.kid.block_y = 0;
    engine.kid.jump_seq(pop_core::anim::seqtable::SEQ_STAND);
    let mut passed_bottom = false;
    for _ in 0..32 {
        engine.tick();
        if engine.current_level() == 7 {
            break;
        }
        assert_eq!((engine.current_level(), engine.kid.room), (6, 1));
        passed_bottom |= engine.kid.y >= 215;
    }
    assert!(passed_bottom);
    assert_eq!(engine.current_level(), 7);
    assert!(engine.kid.alive);
}

#[test]
#[ignore = "requires local Apple II files (make test-assets)"]
fn level13_exit_requires_a_real_vizier_defeat() {
    use pop_core::game::character::Direction;
    use pop_core::render::bgdata::EXIT;

    let mut engine = pop_core::Engine::new();
    let bytes = fs::read(original_source_root().join("Levels/LEVEL13")).unwrap();
    engine.load_level(13, &bytes).unwrap();
    engine.select_level(13);
    engine.select_room(1);
    assert!(engine.guard.active && engine.guard.alive && engine.guard.char_id == 3);

    engine.respawn_kid();
    assert_eq!(engine.current_room(), 23);
    let start = engine.remaining_ticks;
    for _ in 0..4 {
        engine.tick();
    }
    assert!(!engine.guard.vizier_killed && !engine.mover.exit_open);
    assert_eq!(engine.remaining_ticks, start - 4);

    engine.select_room(1);
    assert!(engine.guard.alive);
    engine.select_room(23);
    engine.tick();
    assert!(!engine.guard.vizier_killed && !engine.mover.exit_open);

    // Resolve the last hit on the original level, then let the engine handle the exit.
    engine.select_room(1);
    engine.guard.hp = 1;
    engine.guard.sword = 2;
    engine.guard.face = Direction::Left;
    engine.kid.face = Direction::Right;
    engine.kid.x = engine.guard.x - 5;
    engine.kid.y = engine.guard.y;
    engine.kid.block_y = engine.guard.block_y;
    engine.kid.sword_drawn = 2;
    engine.kid.posn = 154;
    pop_core::combat::resolve_sword_combat(
        engine.active_bp.as_ref().unwrap(),
        13,
        &mut engine.kid,
        &mut engine.guard,
        &[],
        &mut engine.audio,
    );
    assert!(!engine.guard.alive);
    engine.tick();
    assert!(engine.guard.vizier_killed && engine.mover.exit_open);
    let stopped = engine.remaining_ticks;
    for _ in 0..4 {
        engine.tick();
    }
    assert_eq!(engine.remaining_ticks, stopped);
    let bp = engine.active_bp.as_ref().unwrap();
    for room in [3, 5] {
        assert!((0..30).any(|loc| matches!(bp.tile(room, loc), Some((EXIT, spec)) if spec > 0)));
    }
}

#[test]
#[ignore = "requires local Apple II files (make test-assets)"]
fn high_and_medium_apple_ii_fidelity_fixes_verified() {
    let mut engine = original_engine_with_images([1, 2, 3, 4, 7, 9, 12, 13]);

    // H1: LEVEL2 starts facing Left (`KidStartFace = 0xFF` flipped via `SEQ_TURN`)
    engine.select_level(2);
    assert_eq!(
        engine.kid.face,
        pop_core::game::character::Direction::Left,
        "LEVEL2 Kid should start facing Left after initial SEQ_TURN"
    );

    // H2: `orig_strength` persists across levels
    engine.orig_strength = 5;
    engine.select_level(3);
    assert_eq!(engine.kid.max_hp, 5);
    assert_eq!(engine.kid.hp, 5);

    // H11a: Level 3 milestone respawns at Room 2 block 6 facing Left
    engine.level3_milestone = true;
    engine.respawn_kid();
    assert_eq!(engine.kid.room, 2);
    assert_eq!(engine.kid.block_x, 6);
    assert_eq!(engine.kid.face, pop_core::game::character::Direction::Left);

    // H11b: Level 7 falling entry cuts down from Room 17 into the room below
    engine.select_level(7);
    assert_ne!(
        engine.kid.room, 17,
        "Level 7 should cut down from Room 17 into the room below"
    );
    assert!(
        engine.kid.y < 0,
        "Level 7 Kid should start falling from ceiling"
    );

    // H4: Level 12 `mergetimer` 42 -> 1 -> -1 materializes Room 2 phantom bridge
    engine.select_level(12);
    engine.guard.merged = true;
    engine.guard.merge_timer = 1;
    engine.select_room(2);
    // Tick once -> merge_timer becomes -1 (phantom bridge active!)
    engine.tick();
    assert!(engine.guard.phantom_bridge_active());
    // Place Kid on row 0 empty space in Room 2 -> on_ground materializes FLOOR!
    if let Some(bp) = engine.active_bp.as_mut() {
        bp.set_tile(2, 3, pop_core::render::bgdata::SPACE, 0);
    }
    engine.kid.block_x = 3;
    engine.kid.block_y = 0;
    engine.kid.x = pop_core::physics::block_edge(3) + pop_core::physics::ANGLE + 7;
    engine.kid.y = pop_core::physics::floor_y_for(0);
    engine.kid.action = 1;
    engine.kid.jump_seq(pop_core::anim::seqtable::SEQ_STAND);
    engine.tick();
    assert_eq!(
        engine.active_bp.as_ref().unwrap().tile(2, 3).unwrap().0,
        pop_core::render::bgdata::FLOOR,
        "Level 12 phantom bridge should materialize FLOOR on Room 2 row 0 after merge"
    );

    // H13: Upside-down potion (`invert`) flips video and resets on respawn
    engine.select_level(9);
    engine.kid.inverted = true;
    engine.tick();
    assert!(engine.video.inverted);
    engine.respawn_kid();
    assert!(!engine.video.inverted);

    // M2 & M3: Save/Load allowed on Level >= 3, Space shows time without pausing, timer pauses while dead
    engine.select_level(2);
    assert!(engine.export_save_state().is_none());
    engine.select_level(4);
    engine.orig_strength = 4;
    let saved = engine.export_save_state().expect("save allowed on level 4");
    engine.new_game();
    assert_eq!(engine.current_level(), 1);
    assert!(engine.import_save_state(&saved));
    assert_eq!(engine.current_level(), 4);
    assert_eq!(engine.kid.max_hp, 4);

    // Space (`SHOW_TIME`) shows banner without pausing; timer pauses while dead
    engine.set_input(pop_core::input::InputState::SHOW_TIME);
    engine.tick();
    assert!(!engine.paused);
    assert_eq!(engine.time_banner_ticks, 0);
    engine.set_input(0);
    for _ in 0..19 {
        engine.tick();
    }
    assert_eq!(engine.time_banner_ticks, 20);
    engine.kid.alive = false;
    let dead_timer = engine.remaining_ticks;
    engine.tick();
    assert_eq!(
        engine.remaining_ticks, dead_timer,
        "Timer should pause while Kid is dead"
    );
}

#[test]
#[ignore = "requires local Apple II files (make test-assets)"]
fn level1_sword_pickup_and_guard_engarde() {
    use pop_core::audio::SoundId::SwordPickupMusic;
    let mut engine = original_engine_with_images([1]);
    engine.select_level(1);

    // 1. Go to Room 15 row 2 col 3 (facing Left toward sword at col 2), tap Shift once
    engine.select_room(15);
    engine.kid.block_x = 3;
    engine.kid.block_y = 2;
    engine.kid.x = pop_core::physics::block_edge(3) + pop_core::physics::ANGLE + 7;
    engine.kid.y = pop_core::physics::floor_y_for(2);
    engine.kid.face = pop_core::game::character::Direction::Left;
    engine.kid.reread_blocks();
    engine.kid.setup_char();
    engine.set_input(pop_core::input::InputState::ACTION);
    engine.tick();
    engine.set_input(0);
    let mut cue_poses = Vec::new();
    for _ in 0..35 {
        engine.tick();
        if engine.music_wait_cue().is_some() {
            cue_poses.push((engine.kid.posn, engine.kid.flash_ticks));
            assert_gameplay_cue(&mut engine, Some(SwordPickupMusic));
        } else {
            assert_gameplay_cue(&mut engine, None);
        }
    }
    assert_eq!(cue_poses, [(229, 1)]);
    assert!(
        engine.kid.has_sword,
        "Kid MUST pick up Level 1 sword in Room 15 with 1 Shift tap"
    );

    // 2. Run from Room 2 into Room 3 and stop -> auto En Garde in front of Guard!
    engine.select_room(2);
    engine.kid.block_x = 8;
    engine.kid.block_y = 1;
    engine.kid.x = pop_core::physics::block_edge(8) + pop_core::physics::ANGLE + 7;
    engine.kid.y = pop_core::physics::floor_y_for(1);
    engine.kid.face = pop_core::game::character::Direction::Right;
    engine.kid.reread_blocks();
    engine.kid.setup_char();
    engine.kid.reset_cd_buffers();

    engine.set_input(pop_core::input::InputState::RIGHT);
    for _ in 0..35 {
        engine.tick();
        if engine.kid.room == 3 && engine.kid.x > 95 {
            engine.set_input(0);
        }
    }
    assert_eq!(engine.kid.room, 3);
    assert_eq!(
        engine.kid.sword_drawn, 2,
        "Kid MUST draw sword in Room 3 in front of Guard"
    );

    // 3. Sheathe sword with Down, then redraw with a quick 1-frame Shift tap!
    engine.set_input(pop_core::input::InputState::DOWN);
    engine.tick();
    engine.set_input(0);
    for _ in 0..8 {
        engine.tick();
    }
    assert_eq!(engine.kid.sword_drawn, 0);
    assert!(engine.kid.offguard);

    engine.set_input(pop_core::input::InputState::ACTION);
    engine.tick();
    engine.set_input(0);
    for _ in 0..8 {
        engine.tick();
    }
    assert_eq!(
        engine.kid.sword_drawn, 2,
        "A quick Shift tap while offguard should immediately redraw the sword"
    );
}

#[test]
#[ignore = "requires local Apple II files (make test-assets)"]
fn full_intro_attract_loop_and_victory_epilogue() {
    let mut engine = original_intro_levels();
    let bytes = fs::read(original_source_root().join("Levels/LEVEL14")).expect("read level");
    engine.load_level(14, &bytes).expect("load level");

    // 1. Start full Attract Loop: MainBackground -> Presents -> Author -> MainTitle -> Prolog1 -> Cut 0 -> Prolog2 -> TitleBrief -> LEVEL0 Demo
    engine.start_attract_mode();
    assert_eq!(engine.view_mode, pop_core::ViewMode::TitleScreen);
    assert_eq!(engine.video.mode, pop_core::video::VideoMode::Dhgr);
    assert_eq!(
        engine.title.screen,
        pop_core::title::TitleScreen::MainBackground
    );
    assert!(
        engine
            .take_audio_events()
            .contains(&(pop_core::audio::SoundId::PrologueAMusic as u8))
    );

    let mut seen_screens = Vec::new();
    let mut saw_cut0 = false;
    let mut saw_demo0 = false;
    let mut last_screen: Option<u8> = None;

    for _ in 0..900 {
        engine.tick();
        if engine.view_mode == pop_core::ViewMode::TitleScreen {
            let sid = engine.title_screen_id();
            if last_screen != Some(sid) {
                seen_screens.push(sid);
                last_screen = Some(sid);
            }
        } else if engine.view_mode == pop_core::ViewMode::PrincessCutscene
            && engine.current_cutscene() == 0
        {
            saw_cut0 = true;
            last_screen = None;
        } else if engine.view_mode == pop_core::ViewMode::Play && engine.current_level() == 0 {
            saw_demo0 = true;
            break;
        }
    }

    assert_eq!(
        seen_screens,
        vec![0, 1, 0, 2, 0, 3, 4, 5, 0, 6],
        "Attract restores the splash after each credit and before SilentTitle"
    );
    assert!(
        saw_cut0,
        "Attract Loop should play Cut 0 between Prolog1 and Prolog2"
    );
    assert!(
        saw_demo0,
        "Attract Loop should transition from SilentTitle into LEVEL0 Auto-Demo"
    );

    // With no player input, the second pit should lead to a ledge grab and the first fight.
    let mut grabbed = false;
    let mut fought = false;
    let mut defeated_guard = false;
    for _ in 0..600 {
        engine.tick();
        assert!(
            engine.kid.alive,
            "demo died in room {} at command frame {}",
            engine.kid.room, engine.demo.frame
        );
        grabbed |= engine.kid.room == 2 && engine.kid.action == 6;
        fought |= engine.guard.active && engine.kid.sword_drawn == 2;
        defeated_guard |= engine.guard.demo_guard_killed;
        if engine.view_mode != pop_core::ViewMode::Play {
            break;
        }
    }
    assert!(grabbed, "demo should grab the ledge in room 2");
    assert!(fought, "demo should draw the sword against the guard");
    assert!(
        defeated_guard,
        "demo should defeat the guard before running off"
    );
    assert_eq!(engine.kid.room, 24);
    assert_eq!(engine.view_mode, pop_core::ViewMode::TitleScreen);

    // 2. Pressing Action during Intro immediately launches Level 1 (HGR Play)
    engine.start_attract_mode();
    assert_eq!(engine.view_mode, pop_core::ViewMode::TitleScreen);
    engine.set_input(pop_core::input::InputState::ACTION);
    engine.tick();
    engine.set_input(0);
    assert_eq!(engine.view_mode, pop_core::ViewMode::Play);
    assert_eq!(engine.video.mode, pop_core::video::VideoMode::Hgr);
    assert_eq!(engine.current_level(), 1);
    assert!(!engine.attract_mode);

    // 3. Level 14 Room 5 Victory -> Cut 7 (Embrace) -> Epilog (`the_tyrant` + `22-epilogue`)
    engine.select_level(14);
    engine.select_room(5);
    engine.tick();
    assert!(engine.won);
    assert_eq!(engine.view_mode, pop_core::ViewMode::PrincessCutscene);
    assert_eq!(engine.current_cutscene(), 7);
    let mut reached_epilog = false;
    let mut saw_epilog_music = false;
    for _ in 0..140 {
        engine.tick();
        if engine
            .take_audio_events()
            .contains(&(pop_core::audio::SoundId::EpilogueMusic as u8))
        {
            saw_epilog_music = true;
        }
        if engine.view_mode == pop_core::ViewMode::TitleScreen
            && engine.title.screen == pop_core::title::TitleScreen::Epilog
        {
            reached_epilog = true;
            break;
        }
    }
    assert!(
        reached_epilog,
        "Cut 7 completion should automatically enter Victory Epilogue"
    );
    assert!(
        saw_epilog_music,
        "Victory Epilogue should emit EpilogueMusic (22-epilogue)"
    );
}

#[test]
#[ignore = "requires local Apple II files (make test-assets)"]
fn level2_guard_hears_the_plate_behind_him() {
    use pop_core::anim::seqtable::SEQ_STAND;
    use pop_core::audio::SoundId;
    use pop_core::game::character::Direction::{Left, Right};
    use pop_core::physics::{ANGLE, block_edge, floor_y_for};

    let data = fs::read(original_source_root().join("Levels/LEVEL2")).unwrap();
    let mut engine = pop_core::Engine::new();
    engine.load_level(2, &data).unwrap();
    engine.select_level(2);
    engine.select_room(11);
    assert_eq!((engine.guard.face, engine.guard.sword), (Right, 0));

    // Place the Kid on the existing plate in row 1, column 1. No footsteps.
    engine.kid.x = block_edge(1) + ANGLE + 7;
    engine.kid.block_y = 1;
    engine.kid.y = floor_y_for(1);
    engine.kid.face = Right;
    engine.kid.offguard = true;
    engine.kid.jump_seq(SEQ_STAND);
    engine.kid.reread_blocks();
    engine.kid.reset_cd_buffers();
    engine.take_audio_events();
    engine.tick();
    let sounds = engine.take_audio_events();
    assert!(sounds.contains(&(SoundId::PlateDown as u8)));
    assert!(!sounds.contains(&(SoundId::Footstep as u8)));
    assert_eq!((engine.guard.face, engine.guard.sword), (Left, 0));
}

#[test]
#[ignore = "requires local Apple II files (make test-assets)"]
fn level2_room4_guard_recovers_on_return_from_room6() {
    let data = fs::read(original_source_root().join("Levels/LEVEL2")).unwrap();
    let mut engine = pop_core::Engine::new();
    engine.load_level(2, &data).unwrap();
    engine.select_level(2);
    engine.select_room(4);
    let bp = engine.active_bp.as_ref().unwrap();
    assert_eq!(bp.room_links[3].left, 6);
    assert_eq!(bp.room_links[5].right, 4);
    assert_eq!(engine.guard.hp, 3);
    engine.guard.hp = 1;
    engine.guard.on_room_cut(bp, 2, 4, 6, Some(0));
    assert!(!engine.guard.active);
    engine.guard.on_room_cut(bp, 2, 6, 4, Some(1));
    assert_eq!((engine.guard.room, engine.guard.hp), (4, 3));
}

fn original_guard_room(level: u8, room: u8) -> pop_core::Engine {
    let root = original_source_root();
    let mut engine = pop_core::Engine::new();
    let table = pop_core::combat::level_guard_table_name(level);
    let images = fs::read(root.join("Images").join(table)).unwrap();
    engine.load_image_table(table, &images).unwrap();
    let data = fs::read(root.join(format!("Levels/LEVEL{level}"))).unwrap();
    engine.load_level(level, &data).unwrap();
    engine.select_level(level);
    engine.select_room(room);
    engine.kid.has_sword = false;
    engine
}

#[test]
#[ignore = "requires local Apple II files (make test-assets)"]
fn level7_room2_guard_can_overlap_the_blade_from_the_previous_tile() {
    use pop_core::game::character::Direction::Left;
    use pop_core::render::bgdata::SLICER;

    // Frame 166 spans X+1..X+15. The blade in column 7 spans 163..165.
    for (x, sliced) in [(148, false), (149, true), (164, false)] {
        let mut engine = original_guard_room(7, 2);
        engine.kid.x = 184;
        engine.kid.reread_blocks();
        engine.guard.x = x;
        engine.guard.reread_blocks();
        assert_eq!((engine.guard.face, engine.guard.posn), (Left, 166));
        let bp = engine.active_bp.as_mut().unwrap();
        assert_eq!(bp.tile(2, 7).unwrap().0, SLICER);
        bp.set_spec(2, 7, 1); // the active blade closes this tick
        engine.tick();
        let state = engine.active_bp.as_ref().unwrap().tile(2, 7).unwrap().1;
        assert_eq!(state, if sliced { 0x82 } else { 2 });
        assert_eq!(!engine.guard.alive, sliced, "guard at {x}");
        if sliced {
            assert_eq!((engine.guard.posn, engine.guard.x), (178, 155));
        }
    }
}

#[test]
#[ignore = "requires local Apple II files (make test-assets)"]
fn level6_room6_retreat_checks_the_gate_in_room18() {
    use pop_core::anim::seqtable::SEQ_RETREAT;
    use pop_core::render::bgdata::GATE;

    // In frame 160 the original enemy image is 38 lines tall and 5 bytes wide.
    for (spec, expected_x, action) in [(127, 79, 5), (128, 69, 1)] {
        let mut engine = original_guard_room(6, 6);
        let bp = engine.active_bp.as_mut().unwrap();
        assert_eq!(bp.room_links[5].left, 18);
        assert_eq!(bp.tile(18, 19).unwrap().0, GATE);
        bp.set_spec(18, 19, spec);
        engine.guard.x = 72;
        engine.guard.sword = 2;
        engine.guard.jump_seq(SEQ_RETREAT);
        engine.tick();
        assert_eq!((engine.guard.x, engine.guard.action), (expected_x, action));
        assert_eq!(engine.guard.posn, 160);
    }
}

fn original_scene_room(level: u8, room: u8) -> pop_core::Engine {
    use pop_core::game::character::Direction::Right;

    let mut engine = original_guard_room(level, room);
    let images = original_source_root().join("Images");
    let shadow = (level == 5).then_some("IMG.CHTAB4.SHAD");
    for table in ["IMG.CHTAB1", "IMG.CHTAB2", "IMG.CHTAB3"]
        .into_iter()
        .chain(shadow)
    {
        let bytes = fs::read(images.join(table)).unwrap();
        engine.load_image_table(table, &bytes).unwrap();
    }
    engine.kid.has_sword = true;
    engine.kid.face = Right;
    engine.kid.reread_blocks();
    engine.kid.reset_cd_buffers();
    engine.take_audio_events();
    engine
}

#[test]
#[ignore = "requires local Apple II files (make test-assets)"]
fn level5_room24_plate_starts_the_potion_theft() {
    use pop_core::audio::SoundId;
    use pop_core::game::character::Direction::{Left, Right};
    use pop_core::physics::{ANGLE, block_edge, floor_y_for};
    use pop_core::render::bgdata::{FLASK, FLOOR, GATE, UPRESSPLATE};

    let mut engine = original_scene_room(5, 24);
    let bp = engine.active_bp.as_ref().unwrap();
    assert_eq!(bp.tile(24, 1), Some((GATE, 0)));
    // Each of rooms 7 and 24 has two torches and a flask. Draw 6 is 238.
    let initial_phase = 6;
    assert_eq!(bp.tile(24, 3), Some((FLASK, (2 << 5) | initial_phase)));
    assert_eq!(bp.tile(24, 16).unwrap().0, UPRESSPLATE);
    assert_eq!(
        (engine.guard.char_id, engine.guard.x, engine.guard.face),
        (1, 55, Right)
    );

    // Stand on the original plate. Its link raises the gate by four each tick
    // after contact. The tick reaching 20 is playback tick 1 (AUTO.S Shad5).
    engine.kid.x = block_edge(6) + ANGLE + 7;
    engine.kid.block_y = 1;
    engine.kid.y = floor_y_for(1);
    engine.kid.reread_blocks();
    let health = (engine.kid.hp, engine.kid.max_hp);
    engine.tick();
    assert!(
        engine
            .take_audio_events()
            .contains(&(SoundId::PlateDown as u8))
    );
    for state in [4, 8, 12, 16] {
        engine.tick();
        assert_eq!(
            engine.active_bp.as_ref().unwrap().tile(24, 1),
            Some((GATE, state))
        );
        assert_eq!(engine.guard.posn, 15);
    }
    for tick in 1..=83 {
        engine.tick();
        let bp = engine.active_bp.as_ref().unwrap();
        let shadow = &engine.guard;
        let expected = if tick < 26 {
            let elapsed = 5 + tick;
            let phase = (initial_phase + elapsed - 1) % 8 + 1;
            (FLASK, (2 << 5) | phase)
        } else {
            (FLOOR, 0)
        };
        assert_eq!(bp.tile(24, 3), Some(expected), "playback tick {tick}");
        assert_eq!(shadow.active, tick < 83, "playback tick {tick}");
        match tick {
            1 => {
                assert_eq!(bp.tile(24, 1), Some((GATE, 20)));
                assert_eq!((shadow.posn, shadow.x), (15, 55));
            }
            2 => assert_eq!(shadow.posn, 1),
            25 => assert_eq!((shadow.posn, shadow.x), (109, 110)),
            26 => assert_eq!((shadow.posn, shadow.x), (191, 114)),
            46 => assert_eq!(shadow.posn, 198),
            52 => assert_eq!((shadow.posn, shadow.face), (1, Left)),
            // Shad5 checks X < 15 before the next animation step.
            81 => assert_eq!(shadow.x, 15),
            82 => assert_eq!(shadow.x, 11),
            _ => {}
        }
    }
    assert_eq!((engine.kid.hp, engine.kid.max_hp), health);
    let sounds = engine.take_audio_events();
    assert!(!sounds.contains(&(SoundId::LifePotionMusic as u8)));
    assert!(!sounds.contains(&(SoundId::ShortPotionMusic as u8)));
    engine.select_room(11);
    engine.select_room(24);
    assert!(!engine.guard.active);
}

#[test]
#[ignore = "requires local Apple II files (make test-assets)"]
fn level13_jump_from_room3_holds_the_vizier_until_the_kid_is_still() {
    use pop_core::audio::SoundId;
    use pop_core::input::InputState;

    let mut engine = original_scene_room(13, 3);
    assert_eq!(engine.active_bp.as_ref().unwrap().room_links[2].right, 1);
    // Let the falling ceiling from starting room 23 settle before jumping.
    for _ in 0..50 {
        if engine.mover.mobs.is_empty() && engine.mover.trobs.is_empty() {
            break;
        }
        engine.tick();
    }
    assert!(engine.mover.mobs.is_empty() && engine.mover.trobs.is_empty());
    engine.take_audio_events();
    assert_eq!(
        (engine.kid.room, engine.kid.block_x, engine.kid.block_y),
        (3, 7, 0)
    );

    // A two-tick up-right press clears the gap and changes rooms in midair.
    engine.set_input(InputState::RIGHT | InputState::UP);
    let mut cue_ticks = Vec::new();
    for tick in 1..=21 {
        engine.tick();
        if tick == 2 {
            engine.set_input(0);
        }
        for cue in engine.take_audio_events() {
            if cue == SoundId::JaffarMusic as u8 {
                cue_ticks.push(tick);
            }
        }
        if tick < 11 {
            assert_eq!(engine.current_room(), 3);
            continue;
        }
        assert_eq!((engine.current_room(), engine.guard.char_id), (1, 3));
        if tick < 21 {
            assert_eq!(
                (engine.guard.sword, engine.guard.posn),
                (0, 166),
                "tick {tick}"
            );
        }
        match tick {
            11 => assert_eq!(engine.kid.posn, 25),
            20 => assert_eq!(engine.kid.posn, 15),
            _ => {}
        }
    }
    assert_eq!(cue_ticks, [20]);
    assert_eq!((engine.guard.sword, engine.guard.posn), (2, 158));
}

#[test]
#[ignore = "requires local Apple II files (make test-assets)"]
fn level2_dead_weight_follows_link_zero_to_both_gates() {
    use pop_core::anim::seqtable::{SEQ_HARDLAND, SEQ_STAND};
    use pop_core::audio::SoundId;
    use pop_core::physics::{ANGLE, block_edge, floor_y_for};
    use pop_core::render::bgdata::{FLOOR, GATE, UPRESSPLATE};

    for alive in [true, false] {
        let mut engine = original_scene_room(2, 11);
        let bp = engine.active_bp.as_ref().unwrap();
        assert_eq!(bp.tile(11, 11), Some((UPRESSPLATE, 4)));
        assert_eq!(bp.tile(7, 9), Some((GATE, 0)));
        assert_eq!(bp.tile(18, 9), Some((GATE, 0)));
        // The live contact uses link 4 (room 18). JAMPP clears the tile
        // before PUSHPP1 reads link 0, whose chain spans rooms 7 and 18.
        engine.kid.x = block_edge(1) + ANGLE + 7;
        engine.kid.block_y = 1;
        engine.kid.y = floor_y_for(1);
        engine.kid.offguard = true;
        engine.kid.alive = alive;
        if !alive {
            engine.kid.hp = 0;
        }
        engine
            .kid
            .jump_seq(if alive { SEQ_STAND } else { SEQ_HARDLAND });
        engine.kid.anim_char(&mut engine.audio);
        engine.kid.reread_blocks();
        assert_eq!(engine.kid.block_x, 1);
        engine.tick();
        assert!(
            engine
                .take_audio_events()
                .contains(&(SoundId::PlateDown as u8))
        );
        let bp = engine.active_bp.as_ref().unwrap();
        let plate = if alive { (UPRESSPLATE, 4) } else { (FLOOR, 0) };
        assert_eq!(bp.tile(11, 11), Some(plate));
        let timers = [0, 4].map(|index| bp.link_map[index] & 0x1f);
        assert_eq!(timers, if alive { [0, 5] } else { [5, 0] });
        engine.tick();
        let bp = engine.active_bp.as_ref().unwrap();
        assert_eq!(bp.tile(7, 9), Some((GATE, if alive { 0 } else { 4 })));
        assert_eq!(bp.tile(18, 9), Some((GATE, 4)));
        if !alive {
            // At four units per tick, both gates jam open after 47 ticks.
            for _ in 1..47 {
                engine.tick();
            }
            let bp = engine.active_bp.as_ref().unwrap();
            assert_eq!(bp.tile(7, 9), Some((GATE, 0xff)));
            assert_eq!(bp.tile(18, 9), Some((GATE, 0xff)));
        }
    }
}

#[test]
#[ignore = "requires local Apple II files (make test-assets)"]
fn level13_ceiling_falls_follow_the_shared_random_stream() {
    use pop_core::input::InputState;
    use pop_core::render::bgdata::{LOOSE, SPACE};

    let root = original_source_root();
    let mut engine = pop_core::Engine::new();
    for table in ["IMG.CHTAB1", "IMG.CHTAB2", "IMG.CHTAB3"] {
        let images = fs::read(root.join("Images").join(table)).unwrap();
        engine.load_image_table(table, &images).unwrap();
    }
    engine
        .load_level(13, &fs::read(root.join("Levels/LEVEL13")).unwrap())
        .unwrap();
    engine.select_level(13);
    let bp = engine.active_bp.as_ref().unwrap();
    assert_eq!(engine.kid.room, 23);
    assert_eq!(bp.room_links[22].up, 17);
    assert_eq!(bp.room_links[22].left, 16);
    assert_eq!(bp.room_links[15].up, 1);
    // With the engine's initial seed of zero, GRAFIX.S RND advances by
    // (5n + 23) mod 256. SUBS.S CRUMBLE visits columns 7 to 2, storing
    // the negative low nibble of each draw on a loose tile.
    let ceiling = [22, 23, 24, 25, 26, 27];
    assert!(
        ceiling
            .iter()
            .all(|&loc| engine.levels[&13].tile(17, loc) == Some((LOOSE, 0)))
    );
    let delays = ceiling.map(|loc| bp.tile(17, loc).unwrap().1 as i8);
    assert_eq!(delays, [-14, -11, -4, -9, -10, -7]);
    assert_eq!(engine.rng.clone().next_u8(), 189);

    // Tap left to stop outside the falling tiles, then run into room 16.
    // TOPCTRL.S MainLoop draws once per tick before the room change.
    let mut falls = Vec::new();
    engine.set_input(InputState::LEFT);
    for tick in 1..=107 {
        if tick == 2 {
            engine.set_input(0);
        }
        if tick == 46 {
            engine.set_input(InputState::LEFT);
        }
        engine.tick();
        assert_eq!(
            engine.kid.room,
            if tick < 85 { 23 } else { 16 },
            "tick {tick}"
        );
        if tick == 85 {
            assert_eq!(engine.kid.last_cut_dir, Some(0));
            let bp = engine.active_bp.as_ref().unwrap();
            // Column 4 is empty, so the fifth draw goes to column 2.
            // Its zero delay must still start a ten-tick countdown.
            assert_eq!(bp.tile(1, 24), Some((SPACE, 3)));
            let delays = [22, 23, 25, 26, 27].map(|loc| bp.tile(1, loc).unwrap().1 as i8);
            assert_eq!(delays, [0, -5, -6, -3, -12]);
            assert_eq!(engine.rng.clone().next_u8(), 247);
        }
        // MOVER.S gives a newly detached slab zero velocity for one tick.
        for slab in &engine.mover.mobs {
            if matches!(slab.room, 17 | 1) && slab.vel == 0 {
                falls.push((tick, slab.room, slab.x_col / 4));
            }
        }
    }
    assert_eq!(
        falls,
        [
            (14, 17, 4),
            (17, 17, 7),
            (19, 17, 5),
            (20, 17, 6),
            (21, 17, 3),
            (24, 17, 2),
            (95, 1, 2),
            (98, 1, 6),
            (100, 1, 3),
            (101, 1, 5),
            (107, 1, 7),
        ]
    );
}

#[test]
#[ignore = "requires local Apple II files (make test-assets)"]
fn level3_retry_keeps_the_checkpoint_but_resume_restores_the_original_entrance() {
    use pop_core::game::character::Direction::{Left, Right};
    use pop_core::input::InputState;
    use pop_core::physics::{ANGLE, SCRN_LEFT, block_edge};
    use pop_core::render::bgdata::{GATE, GMAXVAL, LOOSE, SPACE, UPRESSPLATE};

    let mut engine = original_scene_room(3, 14);
    let bp = engine.active_bp.as_ref().unwrap();
    assert_eq!((bp.kid_start_scrn, bp.kid_start_block), (9, 24));
    assert_eq!(bp.tile(7, 4), Some((LOOSE, 0)));
    assert_eq!(bp.tile(2, 9), Some((GATE, 0)));
    assert_eq!(bp.tile(14, 8).unwrap().0, UPRESSPLATE);

    // Stand on the original opener. After contact, the gate in room 2
    // rises four units per tick for 47 ticks.
    engine.kid.x = block_edge(8) + ANGLE + 7;
    engine.kid.face = Left;
    engine.kid.reread_blocks();
    engine.kid.reset_cd_buffers();
    for _ in 0..48 {
        engine.tick();
    }
    assert!(engine.active_bp.as_ref().unwrap().tile(2, 9).unwrap().1 >= GMAXVAL);

    // Place Kid at the left boundary, then cross using normal movement.
    // AUTO.S:1550–1553,1589–1600 records the milestone and current maximum.
    engine.select_room(7);
    engine.kid.x = SCRN_LEFT;
    engine.kid.max_hp = 5;
    engine.kid.reread_blocks();
    engine.kid.reset_cd_buffers();
    assert!(!engine.level3_milestone);
    engine.set_input(InputState::LEFT);
    for _ in 0..4 {
        engine.tick();
    }
    engine.set_input(0);
    assert_eq!((engine.kid.room, engine.kid.last_cut_dir), (2, Some(0)));
    assert!(engine.level3_milestone);
    assert_eq!(engine.orig_strength, 5);
    let saved = engine.export_save_state().unwrap();
    let remaining = engine.remaining_ticks;

    // SUBS.S STARTKID removes the loose tile only on a checkpoint retry.
    engine.respawn_kid();
    assert_eq!(
        (engine.kid.room, engine.kid.block_x, engine.kid.face),
        (2, 6, Left)
    );
    assert_eq!(
        engine.active_bp.as_ref().unwrap().tile(7, 4),
        Some((SPACE, 0))
    );

    let first = fs::read(original_source_root().join("Levels/LEVEL1")).unwrap();
    engine.load_level(1, &first).unwrap();
    engine.new_game();
    assert_eq!(engine.current_level(), 1);
    assert_eq!(engine.orig_strength, 3);
    assert!(engine.import_save_state(&saved));
    assert_eq!(
        (engine.kid.room, engine.kid.block_x, engine.kid.block_y),
        (9, 4, 2)
    );
    assert_eq!(engine.kid.face, Right);
    assert_eq!((engine.kid.hp, engine.kid.max_hp), (5, 5));
    assert_eq!(engine.remaining_ticks, remaining);
    assert!(!engine.level3_milestone);
    let bp = engine.active_bp.as_ref().unwrap();
    assert_eq!(bp.tile(7, 4), Some((LOOSE, 0)));
    assert_eq!(bp.tile(2, 9), Some((GATE, 0)));
}

#[test]
#[ignore = "requires local Apple II files (make test-assets)"]
fn original_hud_uses_the_documented_countdown_and_continue_images() {
    use pop_core::anim::seqtable::SEQ_HARDLAND;

    let mut engine = original_scene_room(3, 9);
    let images = original_source_root().join("Images");
    for name in ["IMG.BGTAB1.DUN", "IMG.BGTAB2.DUN"] {
        let bytes = fs::read(images.join(name)).unwrap();
        engine.load_image_table(name, &bytes).unwrap();
    }

    // Technical Information, PDF p. 24 and GAMEBG.S:161–178. An opaque
    // sprite is already present if drawing it again changes no HGR bytes.
    let displayed = |engine: &pop_core::Engine, id, x, y| {
        let page = &engine.video.hgr_pages[engine.video.active_page];
        let mut overlay = page.clone();
        let sprite = engine.image_tables["IMG.BGTAB1.DUN"].get(id).unwrap();
        lay(&mut overlay, sprite, BlitParams::new(x, y, 0, HiresOp::Sta));
        overlay.ram == page.ram
    };
    assert!(engine.import_save_state("v2,3,3,3625,4"));
    for tick in 1..=22 {
        engine.tick();
        if tick >= 20 {
            let page = &engine.video.hgr_pages[engine.video.active_page];
            let mut expected = page.clone();
            let table = &engine.image_tables["IMG.BGTAB1.DUN"];
            // The 55-minute message is hidden for its first two frames.
            for (id, x, y, op) in [
                (0x7d, 11, 90, HiresOp::Sta),
                (0x75, 12, 85, HiresOp::Ora),
                (0x75, 13, 85, HiresOp::Ora),
            ] {
                lay(
                    &mut expected,
                    table.get(id).unwrap(),
                    BlitParams::new(x, y, 0, op),
                );
            }
            assert_eq!(expected.ram == page.ram, tick == 22);
        }
    }

    assert!(engine.import_save_state("v2,3,3,42756,30"));
    for _ in 0..19 {
        engine.tick();
    }
    assert!(!displayed(&engine, 0x7f, 14, 85));
    engine.tick();
    assert_eq!(engine.remaining_seconds(), 60);
    assert!(displayed(&engine, 0x7f, 14, 85));

    engine.kid.hp = 0;
    engine.kid.alive = false;
    engine.kid.jump_seq(SEQ_HARDLAND);
    engine.kid.anim_char(&mut engine.audio);
    for tick in 1..=169 {
        engine.tick();
        if matches!(tick, 4 | 5 | 164 | 165 | 169) {
            assert_eq!(
                displayed(&engine, 0x7c, 13, 168),
                matches!(tick, 5 | 164 | 169),
                "tick {tick}"
            );
        }
    }
    assert_eq!(engine.remaining_seconds(), 60);
}

#[test]
#[ignore = "requires local Apple II files (make test-assets)"]
fn retrying_the_vizier_level_still_displays_level_twelve() {
    // Technical Information, PDF p. 21. Restart on level 13 uses its own
    // starting room but still announces level 12.
    let mut engine = original_scene_room(13, 1);
    let images = original_source_root().join("Images");
    for name in ["IMG.BGTAB1.DUN", "IMG.BGTAB2.DUN"] {
        let bytes = fs::read(images.join(name)).unwrap();
        engine.load_image_table(name, &bytes).unwrap();
    }
    engine.respawn_kid();
    assert_eq!((engine.current_level(), engine.current_room()), (13, 23));
    for tick in 0..=2 {
        let page = &engine.video.hgr_pages[engine.video.active_page];
        let mut expected = page.clone();
        let table = &engine.image_tables["IMG.BGTAB1.DUN"];
        pop_core::render::draw_level_banner(&mut expected, table, 12);
        assert_eq!(expected.ram == page.ram, tick == 2);
        engine.tick();
    }
}

fn original_engine_with_images(levels: impl IntoIterator<Item = u8>) -> pop_core::Engine {
    let root = original_source_root();
    let mut engine = pop_core::Engine::new();
    for entry in fs::read_dir(root.join("Images")).expect("Images dir") {
        let path = entry.expect("image entry").path();
        if let Some(name) = path.file_name().and_then(|s| s.to_str())
            && name.starts_with("IMG.")
        {
            let bytes = fs::read(&path).expect("read image table");
            engine
                .load_image_table(name, &bytes)
                .expect("load image table");
        }
    }
    for level in levels {
        let bytes = fs::read(root.join(format!("Levels/LEVEL{level}"))).expect("read level");
        engine.load_level(level, &bytes).expect("load level");
    }
    engine
}

fn original_intro_levels() -> pop_core::Engine {
    let mut engine = original_engine_with_images([0, 1]);
    engine.load_packed_screen("PAC.PROOM", &original_princess_room());
    engine
}

#[test]
#[ignore = "requires local Apple II files (make test-assets)"]
fn pausing_the_level1_drop_preserves_the_display_until_a_single_step() {
    use pop_core::input::InputState;

    // Use a second run to compare the exact frame, including animated torches.
    let mut paused = original_intro_levels();
    let mut running = original_intro_levels();
    for engine in [&mut paused, &mut running] {
        engine.new_game();
        for _ in 0..4 {
            engine.tick();
        }
    }

    let same_frame = |actual: &pop_core::Engine, expected: &pop_core::Engine| {
        assert_eq!(actual.game.tick_count, expected.game.tick_count);
        assert_eq!(actual.remaining_ticks, expected.remaining_ticks);
        assert_eq!(actual.level_banner_ticks, expected.level_banner_ticks);
        assert_eq!(actual.rng.clone().next_u8(), expected.rng.clone().next_u8());
        let a = &actual.video.hgr_pages[actual.video.active_page];
        let b = &expected.video.hgr_pages[expected.video.active_page];
        assert!(a.ram == b.ram);
        assert!(actual.framebuffer() == expected.framebuffer());
    };
    for tick in 0..18 {
        paused.set_input(if tick == 0 { InputState::PAUSE } else { 0 });
        paused.tick();
        assert!(paused.paused);
        same_frame(&paused, &running);
    }

    // SPECIALK.S:154–158. A fresh Esc permits one frame, then waits again.
    running.tick();
    paused.set_input(InputState::PAUSE);
    paused.tick();
    same_frame(&paused, &running);
    paused.set_input(0);
    paused.tick();
    assert!(paused.paused);
    same_frame(&paused, &running);
    paused.set_input(InputState::KEY_PRESS);
    paused.tick();
    assert!(!paused.paused);
    running.tick();
    same_frame(&paused, &running);
}

#[test]
#[ignore = "requires local Apple II files (make test-assets)"]
fn attract_demo_consumes_the_resume_key_before_starting_level1() {
    use pop_core::input::InputState;
    use pop_core::{INITIAL_TIMER_TICKS, ViewMode};

    let mut engine = original_intro_levels();
    engine.start_attract_mode();
    for _ in 0..900 {
        engine.tick();
        if engine.view_mode == ViewMode::Play {
            break;
        }
    }
    assert_eq!(engine.view_mode, ViewMode::Play);
    assert_eq!(engine.current_level(), 0);
    assert!(engine.attract_mode && engine.demo.active);

    let frame = engine.demo.frame;
    for mask in [InputState::PAUSE, 0, InputState::PAUSE, 0] {
        engine.set_input(mask);
        engine.tick();
        assert!(engine.paused && engine.demo.active);
    }
    assert_eq!(engine.demo.frame, frame + 1);

    // KEYS clears the resume key before DEMOKEYS. Holding Space produces
    // no fresh keypress, so only the next press may interrupt the demo.
    engine.set_input(InputState::SHOW_TIME);
    engine.tick();
    assert!(!engine.paused);
    engine.tick();
    engine.set_input(0);
    engine.tick();
    assert_eq!(engine.current_level(), 0);
    assert!(engine.attract_mode && engine.demo.active);

    engine.set_input(InputState::SHOW_TIME);
    engine.tick();
    assert_eq!(engine.view_mode, ViewMode::Play);
    assert_eq!((engine.current_level(), engine.current_room()), (1, 1));
    assert!(!engine.attract_mode && !engine.demo.active);
    assert_eq!(engine.remaining_ticks, INITIAL_TIMER_TICKS);
    assert_eq!((engine.kid.hp, engine.kid.max_hp), (3, 3));
    assert!(!engine.kid.has_sword);
    assert_eq!(engine.time_banner_ticks, 0);
}

#[test]
#[ignore = "requires local Apple II files (make test-assets)"]
fn original_level14_victory_waits_for_a_key_after_the_final_palace() {
    use pop_core::ViewMode;
    use pop_core::audio::SoundId;
    use pop_core::input::InputState;
    use pop_core::title::TitleScreen::*;

    let mut engine = original_intro_levels();
    let level = fs::read(original_source_root().join("Levels/LEVEL14")).unwrap();
    engine.load_level(14, &level).unwrap();
    engine.select_level(14);
    engine.select_room(5);
    engine.tick();
    assert!(engine.won && engine.current_cutscene() == 7);
    let mut cards = Vec::new();
    let mut cues = Vec::new();
    for tick in 1..=400 {
        engine.tick();
        cues.extend(engine.take_audio_events());
        if engine.view_mode == ViewMode::TitleScreen {
            let card = engine.title.screen;
            if engine.title.frame == 0 {
                cards.push((tick, card));
            }
            if card == Blackout {
                break;
            }
        }
    }
    assert_eq!(
        cards,
        [
            (74, Epilog),
            (235, VictoryPalace),
            (258, Curtain),
            (276, Blackout)
        ]
    );
    for cue in [
        SoundId::EmbraceMusic,
        SoundId::EpilogueMusic,
        SoundId::CurtainMusic,
    ] {
        assert_eq!(cues.iter().filter(|&&id| id == cue as u8).count(), 1);
    }
    for _ in 0..240 {
        engine.tick();
    }
    assert!(engine.won && engine.title.screen == Blackout);
    engine.set_input(InputState::KEY_PRESS);
    engine.tick();
    assert!(engine.attract_mode && !engine.won);
    assert_eq!(engine.title.screen, MainBackground);
}

#[test]
#[ignore = "requires local Apple II files (make test-assets)"]
fn original_clipping_shadow_emerges_at_the_mirror_edge() {
    use pop_core::anim::seqtable::SEQ_RUNJUMP;
    use pop_core::game::character::Direction::Left;
    use pop_core::render::bgdata::MIRROR;

    let mut engine = original_intro_levels();
    let level = fs::read(original_source_root().join("Levels/LEVEL4")).unwrap();
    engine.load_level(4, &level).unwrap();
    engine.select_level(4);
    engine.select_room(4);
    engine.mover.exit_open = true;
    // Cross the glass during the running jump so COLL.S actually breaks it.
    engine.kid.face = Left;
    engine.kid.x = 156;
    engine.kid.reread_blocks();
    engine.kid.reset_cd_buffers();
    engine.kid.jump_seq(SEQ_RUNJUMP);
    for _ in 0..12 {
        engine.tick();
        if engine.guard.mirror_split_done {
            break;
        }
    }
    assert_eq!(
        engine.active_bp.as_ref().unwrap().tile(4, 4),
        Some((MIRROR, 86))
    );
    assert!(engine.guard.active && engine.guard.char_id == 1);
    // TOPCTRL.S:843–858 clips the live Shadow at mirx * 4 + 1 HGR bytes.
    let shadow = engine
        .draw_lists
        .mid
        .iter()
        .find(|cmd| cmd.op == HiresOp::Eor)
        .unwrap();
    assert_eq!(shadow.clip.left, 17);
}

#[test]
#[ignore = "requires local Apple II files (make test-assets)"]
fn original_clipping_stair_frames_follow_the_rising_exit() {
    use pop_core::input::InputState;
    use pop_core::physics::{ANGLE, block_edge};
    use pop_core::render::bgdata::{DOOR, EXIT};
    use pop_core::render::lists::MidTable;

    let mut engine = original_intro_levels();
    engine.select_level(1);
    engine.select_room(9);
    let bp = engine.active_bp.as_mut().unwrap();
    assert_eq!(bp.tile(9, 13), Some((EXIT, 0)));
    assert!(engine.mover.push_pp(bp, 9, 0, &mut engine.audio));
    engine.kid.x = block_edge(3) + ANGLE + 7;
    engine.kid.reread_blocks();
    engine.kid.reset_cd_buffers();

    // CTRL.S:1152–1168 accepts Up as soon as the door has risen 30 lines.
    // The climb starts before the door finishes its 43-line travel.
    let mut tops = Vec::new();
    for tick in 1..=48 {
        engine.set_input(if tick == 30 { InputState::UP } else { 0 });
        engine.tick();
        if (224..=228).contains(&engine.kid.posn) {
            let lists = &engine.draw_lists;
            let door = lists.back.iter().find(|cmd| cmd.coded_img == DOOR).unwrap();
            let kid = lists
                .mid
                .iter()
                .find(|cmd| cmd.table == MidTable::Char(0))
                .unwrap();
            assert_eq!(kid.clip.top, i16::from(door.yco) + 2, "tick {tick}");
            tops.push(kid.clip.top);
        }
    }
    // FRAMEADV.S:1650–1659 and CTRLSUBS.S:1317–1328. Ay = 125 for row 1.
    assert_eq!(tops, [74, 73, 72, 71, 70, 70, 70, 70, 70, 70]);
}

#[test]
#[ignore = "requires local Apple II files (make test-assets)"]
fn original_clipping_ceiling_checks_both_top_tiles_except_on_contact() {
    use pop_core::physics::floor_y_for;
    use pop_core::render::bgdata::{FLOOR, POSTS, SPACE};

    let mut engine = original_scene_room(2, 16);
    let bp = engine.active_bp.as_ref().unwrap();
    assert_eq!(
        [4, 5, 6].map(|loc| bp.tile(16, loc).unwrap().0),
        [FLOOR, POSTS, SPACE]
    );
    let tables = ["IMG.CHTAB1", "IMG.CHTAB2"].map(|name| engine.image_tables.get(name));
    let kid = &mut engine.kid;
    kid.block_y = 1;
    kid.y = floor_y_for(1);
    // At x=143 the left edge is under the post and the right is in space.
    // Only the action-0 poses from JUMPUP and HANGDROP ignore the right edge.
    for (x, posn, action, expected) in [
        (129, 80, 1, 66),
        (143, 80, 1, 0),
        (143, 79, 1, 0),
        (143, 79, 0, 66),
        (143, 81, 0, 66),
        (157, 79, 0, 0),
    ] {
        kid.x = x;
        kid.posn = posn;
        kid.action = action;
        kid.setup_char();
        kid.reread_blocks();
        kid.get_edges(&tables);
        assert_eq!(kid.top_block, 0);
        assert_eq!(kid.right_block, kid.left_block + 1);
        assert_eq!(
            kid.compute_crop_rect(bp).top,
            expected,
            "x={x}, pose={posn}, action={action}"
        );
    }
}

fn original_warning_room(level: u8) -> pop_core::Engine {
    let mut engine = original_intro_levels();
    let data = fs::read(original_source_root().join(format!("Levels/LEVEL{level}"))).unwrap();
    engine.load_level(level, &data).unwrap();
    engine.select_level(level);
    engine.kid.face = pop_core::game::character::Direction::Left;
    engine.take_audio_events();
    engine
}

fn assert_gameplay_cue(engine: &mut pop_core::Engine, expected: Option<pop_core::audio::SoundId>) {
    let mut events = engine.take_audio_events();
    events.retain(|&id| pop_core::audio::SoundId::is_music(id));
    let tick = engine.game.tick_count;
    assert_eq!(
        events,
        expected.map(|id| id as u8).as_slice(),
        "tick {tick}"
    );
    assert_eq!(engine.music_wait_cue(), expected, "tick {tick}");
}

#[test]
#[ignore = "requires local Apple II files (make test-assets)"]
fn original_warning_level1_waits_for_the_opening_landing_and_only_burns_torches() {
    use pop_core::audio::SoundId::DangerMusic;

    let mut engine = original_intro_levels();
    engine.take_audio_events();
    engine.new_game();
    assert_gameplay_cue(&mut engine, None);
    // TOPCTRL.S:153–157,1608–1631. The first static pose is the crouch.
    for tick in 1..=7 {
        engine.tick();
        assert_gameplay_cue(&mut engine, (tick == 7).then_some(DangerMusic));
        match tick {
            5 => assert_eq!((engine.kid.posn, engine.kid.y), (107, 118)),
            7 => assert_eq!(engine.kid.posn, 109),
            _ => {}
        }
    }

    // BURN uses a private copy of the torch phases during playback.
    let time = (engine.game.tick_count, engine.remaining_ticks);
    let tiles = engine.active_bp.as_ref().unwrap().blue_spec;
    let page = engine.framebuffer().to_vec();
    let mut changed = false;
    for _ in 0..8 {
        engine.tick_music();
        changed |= engine.framebuffer() != page;
        assert_eq!((engine.game.tick_count, engine.remaining_ticks), time);
        assert_eq!(engine.kid.posn, 109);
        assert_eq!(engine.music_wait_cue(), Some(DangerMusic));
        assert!(engine.take_audio_events().is_empty());
    }
    assert!(changed);
    assert!(engine.active_bp.as_ref().unwrap().blue_spec == tiles);
    engine.tick();
    assert_eq!(engine.kid.posn, 110);
    assert_gameplay_cue(&mut engine, None);

    engine.respawn_kid();
    assert_gameplay_cue(&mut engine, None);
    for _ in 0..25 {
        engine.tick();
        assert_gameplay_cue(&mut engine, None);
    }
}

#[test]
#[ignore = "requires local Apple II files (make test-assets)"]
fn original_warning_level4_requires_the_open_exit_and_the_left_cut_once() {
    use pop_core::audio::SoundId::{DangerMusic, ExitOpenMusic};
    use pop_core::input::InputState;
    use pop_core::render::bgdata::{EXIT, MIRROR};

    let mut engine = original_warning_room(4);
    assert_eq!(engine.active_bp.as_ref().unwrap().room_links[10].left, 4);
    for visit in 1..=3 {
        engine.select_room(11);
        assert_eq!((engine.kid.x, engine.kid.block_y), (86, 0));
        if visit == 2 {
            // MOVER.S:777–805. The real plate opens the exit in room 24.
            let bp = engine.active_bp.as_mut().unwrap();
            assert_eq!(bp.tile(24, 12), Some((EXIT, 0)));
            assert!(engine.mover.push_pp(bp, 4, 17, &mut engine.audio));
            for tick in 1..=43 {
                engine.tick();
                assert_gameplay_cue(&mut engine, (tick == 43).then_some(ExitOpenMusic));
            }
            let bp = engine.active_bp.as_ref().unwrap();
            assert_eq!(bp.tile(24, 12), Some((EXIT, 172)));
            assert_eq!(bp.tile(4, 4).unwrap().0, MIRROR);
        }
        assert_eq!(engine.mover.exit_open, visit != 1);
        // AUTO.S:1550,1639–1658. Release Left at the cut and let the run stop.
        for tick in 1..=25 {
            engine.set_input(if tick <= 13 { InputState::LEFT } else { 0 });
            engine.tick();
            assert_eq!(engine.current_room(), if tick < 13 { 11 } else { 4 });
            assert_gameplay_cue(
                &mut engine,
                (visit == 2 && tick == 24).then_some(DangerMusic),
            );
            if tick == 24 {
                assert_eq!(engine.kid.posn, 15);
            }
        }
    }
}

#[test]
#[ignore = "requires local Apple II files (make test-assets)"]
fn original_warning_level6_waits_for_the_first_entry_with_the_shadow() {
    use pop_core::audio::SoundId::DangerMusic;
    use pop_core::input::InputState;

    let mut engine = original_warning_room(6);
    assert_eq!(engine.active_bp.as_ref().unwrap().room_links[17].left, 1);
    for visit in 1..=2 {
        engine.select_room(18);
        assert_eq!((engine.kid.x, engine.kid.block_y), (100, 1));
        // Jump across the gap, then run into room 1. ADDGUARD spawns the
        // Shadow on each entry but cues Danger only once (AUTO.S:1783–1804).
        for tick in 1..=37 {
            engine.set_input(match tick {
                1..=2 => InputState::LEFT | InputState::UP,
                21..=25 => InputState::LEFT,
                _ => 0,
            });
            engine.tick();
            assert_eq!(engine.current_room(), if tick < 25 { 18 } else { 1 });
            if tick >= 25 {
                assert!(engine.guard.active && engine.guard.char_id == 1);
                assert_eq!(engine.guard.posn, 15);
            }
            match tick {
                25 => assert_eq!(engine.kid.posn, 5),
                36 => assert_eq!(engine.kid.posn, 15),
                _ => {}
            }
            assert_gameplay_cue(
                &mut engine,
                (visit == 1 && tick == 36).then_some(DangerMusic),
            );
        }
    }
}

#[test]
#[ignore = "requires local Apple II files (make test-assets)"]
fn original_princess_room_flashes_five_times_then_animates_during_the_wait() {
    use pop_core::audio::SoundId;

    let mut engine = original_intro_levels();
    engine.select_cutscene(0);
    let clock = engine.remaining_ticks;
    for _ in 0..128 {
        engine.tick();
        assert!(!engine.finish_cutscene_flash());
    }
    for frame in 84..=88 {
        engine.tick();
        let hidden = engine.video.hgr_pages[engine.video.active_page].clone();
        assert!(engine.framebuffer().iter().all(|&byte| byte == 0xff));
        let time = engine.game.tick_count;
        assert!(engine.finish_cutscene_flash());
        assert!(!engine.finish_cutscene_flash());
        assert_eq!(
            (engine.game.tick_count, engine.cutscene.frame),
            (time, frame)
        );
        assert!(engine.framebuffer().iter().any(|&byte| byte != 0xff));
        assert!(hidden.ram == engine.video.hgr_pages[engine.video.active_page].ram);
    }
    assert_eq!(engine.music_wait_cue(), Some(SoundId::MagicMusic));
    engine.cutscene.set_playing(true);
    let torch = |page: &HgrPage, x: usize| {
        (102..=113)
            .flat_map(|y| (x..x + 2).map(move |x| page.read_byte(x, y)))
            .collect::<Vec<_>>()
    };
    let mut changed = [0, 0];
    for step in 0..16 {
        let before = engine.video.hgr_pages[engine.video.active_page].clone();
        engine.tick();
        let after = &engine.video.hgr_pages[engine.video.active_page];
        for (i, x) in [13, 25].into_iter().enumerate() {
            if torch(&before, x) != torch(after, x) {
                assert_ne!(i, step % 2, "PBURN must start on the right and alternate");
                changed[i] += 1;
            }
        }
        assert_eq!(engine.cutscene.frame, 88);
        assert_eq!(engine.remaining_ticks, clock);
        assert!(!engine.finish_cutscene_flash());
    }
    assert!(changed.into_iter().all(|count| count > 0));
    engine.cutscene.set_playing(false);
    engine.tick();
    assert_eq!(engine.cutscene.frame, 89);
}

#[test]
#[ignore = "requires local Apple II files (make test-assets)"]
fn original_draw_order_places_the_falling_ceiling_among_characters() {
    use pop_core::render::bgdata::{FFALLING, LOOSED};
    use pop_core::render::lists::MidTable;
    let mut engine = pop_core::Engine::new();
    for table in [
        "IMG.CHTAB1",
        "IMG.CHTAB2",
        "IMG.CHTAB3",
        "IMG.BGTAB1.DUN",
        "IMG.BGTAB2.DUN",
    ] {
        let images = fs::read(original_source_root().join("Images").join(table)).unwrap();
        engine.load_image_table(table, &images).unwrap();
    }
    let data = fs::read(original_source_root().join("Levels/LEVEL13")).unwrap();
    engine.load_level(13, &data).unwrap();
    engine.select_level(13);
    for tick in 1..=24 {
        if tick == 5 {
            engine.set_input(pop_core::input::InputState::LEFT);
        }
        engine.tick();
    }

    // Run under the slab in column 5. Its anchor and the Kid's left edge
    // now land in the same drawobjs cell (15), with the slab in front.
    assert_eq!(
        (
            engine.kid.room,
            engine.kid.left_block,
            engine.kid.bottom_block
        ),
        (23, 5, 1)
    );
    let mid = &engine.draw_lists.mid;
    assert_eq!((mid[0].table, mid[0].yco), (MidTable::Char(0), 118));
    let anchors = mid
        .iter()
        .filter(|cmd| cmd.table == MidTable::BgCoded && cmd.image == LOOSED[FFALLING as usize])
        .map(|cmd| (cmd.xco, cmd.yco))
        .collect::<Vec<_>>();
    assert_eq!(anchors, [(20, 83), (28, 125), (12, 44), (16, 29)]);

    engine.tick();
    assert_eq!(engine.kid.posn, 109);
    let mid = &engine.draw_lists.mid;
    assert_eq!(mid[0].table, MidTable::Char(1));
    assert_eq!(mid[3].yco, 107);
    assert_eq!(mid.last().unwrap().image, 0x41);
    // Draw the same scene once with the first slab behind the Kid instead.
    let mut behind = engine.draw_lists.clone();
    behind.mid[..5].rotate_left(1);
    let tables = ["IMG.CHTAB1", "IMG.CHTAB2", "IMG.CHTAB3"].map(|key| engine.image_tables.get(key));
    let mut page = HgrPage::new();
    behind.draw_all(
        &mut page,
        &mut PeelBuffer::new(),
        &engine.image_tables["IMG.BGTAB1.DUN"],
        &engine.image_tables["IMG.BGTAB2.DUN"],
        &tables,
    );
    let shown = &engine.video.hgr_pages[engine.video.active_page];
    // Below the announcement, at HGR byte 23 in scanline 100.
    assert_eq!(shown.read_byte(23, 100), 0x88);
    assert_eq!(page.read_byte(23, 100), 0xfe);
}

#[test]
#[ignore = "requires local Apple II files (make test-assets)"]
fn original_exit_effects_play_in_reverse_order_before_the_song() {
    use pop_core::audio::SoundId::{ExitOpenMusic, GateDown, GateSlam, PlateDown, RaisingExit};
    use pop_core::physics::{ANGLE, block_edge, floor_y_for};

    let mut engine = original_warning_room(4);
    engine.select_room(4);
    // Stand on tile 17. Its plate opens the exit in room 24.
    engine.kid.x = block_edge(7) + ANGLE + 7;
    engine.kid.block_y = 1;
    engine.kid.y = floor_y_for(1);
    engine.kid.reread_blocks();
    engine.tick();
    assert_eq!(engine.take_audio_events(), [PlateDown as u8]);
    engine.tick();
    assert_eq!(engine.take_audio_events(), [RaisingExit as u8]);
    // MOVER.S:54,246–256,629–655,810–830. The entrance slams shut
    // on tick three (172 - 40 - 60 - 80). Its sound is registered last.
    engine.tick();
    assert_eq!(
        engine.take_audio_events(),
        [GateSlam as u8, RaisingExit as u8]
    );
    for _ in 0..41 {
        engine.tick();
    }
    // MOVER.S:783–802 adds RaisingExit before GateDown on the last tick.
    let mut expected = vec![RaisingExit as u8; 40];
    expected.extend([GateDown as u8, RaisingExit as u8, ExitOpenMusic as u8]);
    assert_eq!(engine.take_audio_events(), expected);
    assert_eq!(engine.music_wait_cue(), Some(ExitOpenMusic));
}

#[test]
#[ignore = "requires local Apple II files (make test-assets)"]
fn original_startkid_plate_waits_until_the_first_gameplay_frame() {
    use pop_core::audio::SoundId::{PlateDown, PrologueAMusic, Splat};

    let mut engine = original_intro_levels();
    engine.start_attract_mode();
    engine.new_game();
    // Reading the earlier title cue must leave STARTKID's plate intact.
    assert_eq!(engine.take_audio_events(), [PrologueAMusic as u8]);
    assert!(engine.take_audio_events().is_empty());
    // Immediate feedback from a rejected save must not flush the plate either.
    assert_eq!(engine.export_save_state(), None);
    assert_eq!(engine.take_audio_events(), [Splat as u8]);
    engine.tick();
    assert_eq!(engine.take_audio_events(), [PlateDown as u8]);
}

fn original_princess_room() -> Vec<u8> {
    pop_assets::load_princess_room(&original_source_root())
        .expect("read princess room")
        .expect("expected Screens/PAC.PROOM or DRAZ/SS/PAC.HG and PAC.SS4")
}

#[test]
#[ignore = "requires local Apple II files (make test-assets)"]
fn princess_room_openings_match_the_original_screen_anchors() {
    use pop_core::render::draw_princess_room_overlays;
    use pop_core::video::unpack::try_sng_expand;

    let mut engine = original_intro_levels();
    let backdrop = try_sng_expand(&engine.packed_screens["PAC.PROOM"]).unwrap();
    // The archive's IP/PAC.PROOM already contains two heads; SS/PAC.HG
    // already contains a glass. Neither belongs in the empty room.
    if !original_source_root().join("Screens/PAC.PROOM").is_file() {
        for y in 106..=114 {
            assert!((16..=24).all(|x| backdrop.read_byte(x, y) == 0x80));
        }
        for y in 127..=137 {
            assert!((18..=21).all(|x| backdrop.read_byte(x, y) == 0x80));
        }
    }

    for id in 0..=8 {
        engine.select_cutscene(id);
        let side = if id == 0 {
            "IMG.CHTAB6.A"
        } else {
            "IMG.CHTAB6.B"
        };
        let images = &engine.image_tables[side];
        let mut expected = backdrop.clone();
        let glass = !matches!(id, 0 | 7);
        let state = if id == 6 { 8 } else { 3 };
        draw_princess_room_overlays(
            &mut expected,
            images,
            state,
            0,
            0,
            glass,
            glass && id != 6,
            false,
        );

        // SUBS.S startP0..8 and CTRLSUBS.S SETUPCHAR, in 280-pixel coordinates.
        // Mirrored poses use the right edge, including the odd-pixel adjustment.
        let mut actor = |image, px: i16, y, mirror, op| {
            let p = BlitParams::new(px.div_euclid(7), y, px.rem_euclid(7) as u8, op);
            lay(
                &mut expected,
                images.get(image).unwrap(),
                p.mirrored(mirror),
            );
        };
        match id {
            0 => {
                actor(80, 279, 151, false, HiresOp::Mask);
                actor(25, 125, 151, false, HiresOp::Mask);
            }
            1 | 3 => actor(25, 124, 151, true, HiresOp::Mask),
            2 => {
                actor(44, 62, 147, false, HiresOp::And);
                actor(41, 62, 151, false, HiresOp::Mask);
            }
            4 => actor(25, 168, 154, true, HiresOp::Mask), // Mouse starts offscreen.
            5 => actor(25, 205, 151, false, HiresOp::Mask),
            6 => {} // The room must be empty at time-out.
            7 => actor(45, 156, 149, false, HiresOp::Mask),
            8 => {
                actor(62, 144, 154, false, HiresOp::Mask);
                let mouse = engine.image_tables["IMG.CHTAB2"].get(68).unwrap();
                lay(
                    &mut expected,
                    mouse,
                    BlitParams::new(24, 152, 4, HiresOp::Mask),
                );
            }
            _ => unreachable!(),
        }
        draw_princess_room_overlays(&mut expected, images, state, 0, 0, false, false, true);
        let actual = &engine.video.hgr_pages[engine.video.active_page];
        assert!(
            expected.ram == actual.ram,
            "incorrect composition of cut {id}"
        );
    }
}
