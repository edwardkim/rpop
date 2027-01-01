//! Synthetic DHGR screens for the MASTER.S splash, overlays and story cards.
use pop_core::Engine;
use pop_core::video::{DHGR_BYTES_PER_LINE, SCREEN_HEIGHT};

fn packed(even: u8, odd: u8) -> Vec<u8> {
    let mut data = vec![0]; // DBLEXPAND skips the crunch type.
    for _ in 0..DHGR_BYTES_PER_LINE {
        data.extend([0x80 | even, 96, 0x80 | odd, 96]);
    }
    data
}

fn overlay(column: u8, value: u8) -> [u8; 5] {
    [0x80, column, 91, value, 0xff]
}

#[test]
fn each_credit_and_both_title_previews_apply_one_delta_to_a_clean_splash() {
    let mut engine = Engine::new();
    engine.load_packed_screen("PAC.SPLASH", &packed(1, 2));
    engine.load_packed_screen("DEL.PRESENTS", &overlay(6, 11));
    engine.load_packed_screen("DEL.BYLINE", &overlay(7, 12));
    engine.load_packed_screen("DEL.TITLE", &overlay(79, 13));

    // MASTER.S CleanScreen restores the unlettered page between overlays.
    for id in [1, 2, 3, 0, 6, 1, 0] {
        engine.select_title_screen(id);
        assert!(engine.title_uses_framebuffer());
        for y in 0..SCREEN_HEIGHT {
            for x in 0..DHGR_BYTES_PER_LINE {
                let expected = match (id, x, y) {
                    (1, 6, 91) => 11,
                    (2, 7, 91) => 12,
                    (3 | 6, 79, 91) => 13,
                    (_, _, _) if y % 2 == 0 => 1,
                    _ => 2,
                };
                assert_eq!(
                    engine.video.dhgr.read_byte(x, y),
                    expected,
                    "card {id} at {x},{y}"
                );
            }
        }
    }
}

#[test]
fn story_previews_show_the_entire_packed_page_without_any_splash() {
    let mut engine = Engine::new();
    let cards = [(4, "PAC.PROLOG"), (5, "PAC.SUMUP"), (8, "PAC.EPILOG")];
    for (id, name) in cards {
        engine.load_packed_screen(name, &packed(id, id + 1));
    }
    for (id, name) in cards {
        engine.select_title_screen(id);
        assert!(engine.title_uses_framebuffer(), "{name}");
        assert_eq!(engine.video.dhgr.read_byte(0, 0), id);
        assert_eq!(engine.video.dhgr.read_byte(79, 191), id + 1);
    }
    engine.select_title_screen(7);
    assert!(!engine.title_uses_framebuffer());
    engine.load_packed_screen("PAC.PROLOG", &[0, 0x81, 97]);
    engine.select_title_screen(4);
    assert!(!engine.title_uses_framebuffer());
    engine.select_title_screen(8);
    assert!(engine.title_uses_framebuffer());
}

#[test]
fn a_delta_needs_a_complete_splash_even_after_another_page_was_shown() {
    let mut engine = Engine::new();
    engine.load_packed_screen("PAC.SUMUP", &packed(4, 5));
    engine.load_packed_screen("DEL.TITLE", &overlay(1, 6));
    engine.select_title_screen(5);
    assert!(engine.title_uses_framebuffer());
    engine.select_title_screen(3);
    assert!(!engine.title_uses_framebuffer());

    let mut truncated = packed(7, 8);
    truncated.pop();
    engine.load_packed_screen("PAC.SPLASH", &truncated);
    for id in [0, 3, 6] {
        engine.select_title_screen(id);
        assert!(!engine.title_uses_framebuffer());
    }
    engine.select_title_screen(5);
    assert!(engine.title_uses_framebuffer());
}

#[test]
fn missing_and_unterminated_overlays_only_disable_the_cards_that_use_them() {
    let mut engine = Engine::new();
    engine.load_packed_screen("PAC.SPLASH", &packed(2, 3));
    engine.load_packed_screen("DEL.PRESENTS", &overlay(4, 6));
    engine.load_packed_screen("DEL.TITLE", &overlay(4, 7)[..4]);
    for id in [2, 3, 6] {
        engine.select_title_screen(id);
        assert!(!engine.title_uses_framebuffer());
    }
    engine.select_title_screen(1);
    assert!(engine.title_uses_framebuffer());
    assert_eq!(engine.video.dhgr.read_byte(4, 91), 6);
}

#[test]
fn replacing_packed_data_refreshes_both_the_backdrop_and_its_overlays() {
    let mut engine = Engine::new();
    engine.load_packed_screen("PAC.SPLASH", &packed(1, 2));
    engine.load_packed_screen("DEL.TITLE", &overlay(1, 3));
    engine.select_title_screen(3);
    assert_eq!(engine.video.dhgr.read_byte(1, 91), 3);
    engine.load_packed_screen("DEL.TITLE", &[0x80, 1]);
    engine.select_title_screen(3);
    assert!(!engine.title_uses_framebuffer());
    engine.load_packed_screen("PAC.SPLASH", &packed(4, 5));
    engine.load_packed_screen("DEL.TITLE", &overlay(2, 6));
    for id in [3, 6] {
        engine.select_title_screen(id);
        assert!(engine.title_uses_framebuffer());
        assert_eq!(engine.video.dhgr.read_byte(1, 91), 5);
        assert_eq!(engine.video.dhgr.read_byte(2, 91), 6);
    }
}

#[test]
fn prologue_wipes_over_the_clean_splash_and_leaves_no_title_overlay() {
    let mut engine = Engine::new();
    engine.load_packed_screen("PAC.SPLASH", &packed(1, 2));
    engine.load_packed_screen("DEL.TITLE", &overlay(79, 3));
    engine.load_packed_screen("PAC.PROLOG", &packed(4, 5));
    engine.start_attract_mode();
    // Advance through the restored backdrops and both publisher cards.
    for _ in 0..5 {
        engine.title.frame = engine.title.duration - 1;
        engine.tick();
    }
    assert_eq!(engine.title_screen_id(), 3);
    assert_eq!(engine.video.dhgr.read_byte(79, 91), 3);
    engine.title.frame = engine.title.duration - 1;
    engine.tick();
    assert_eq!(engine.title_screen_id(), 4);
    for frame in 0..=6 {
        for col in 0..80 {
            let expected = if col < frame * 80 / 6 { 5 } else { 2 };
            assert_eq!(engine.video.dhgr.read_byte(col, 91), expected);
        }
        engine.tick();
    }
}
