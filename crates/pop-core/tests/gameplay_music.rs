//! TOPCTRL.S SongCues with synthetic levels and real sequence bytecode.
mod common;

use pop_core::anim::seqtable::SEQ_DRINKPOTION;
use pop_core::audio::SoundId::{self, *};
use pop_core::input::InputState;
use pop_core::render::bgdata::EXIT;
use pop_core::{Engine, ViewMode};

fn assert_cue(engine: &mut Engine, expected: Option<SoundId>) {
    let mut events = engine.take_audio_events();
    events.retain(|&id| SoundId::is_music(id));
    assert_eq!(events, expected.map(|id| id as u8).as_slice());
    assert_eq!(engine.music_wait_cue(), expected);
}

fn drink(kind: u8, hp: u8) -> Engine {
    let mut engine = common::play(3, common::flat_level());
    engine.kid.hp = hp;
    engine.kid.pending_potion = Some(kind);
    engine.kid.jump_seq(SEQ_DRINKPOTION);
    for _ in 0..17 {
        engine.tick();
        assert_cue(&mut engine, None);
    }
    assert_eq!(engine.kid.pending_potion, Some(kind));
    engine.tick();
    assert_eq!(engine.kid.posn, 205);
    assert_eq!(engine.kid.pending_potion, None);
    assert_cue(&mut engine, None);
    engine
}

#[test]
fn drinking_a_small_potion_at_full_strength_never_flashes_or_requests_music() {
    let mut engine = drink(1, 3);
    for _ in 0..30 {
        assert_eq!((engine.kid.hp, engine.kid.max_hp), (3, 3));
        assert_eq!(engine.kid.flash_ticks, 0);
        assert_eq!(engine.video.flash_rgb, None);
        engine.tick();
        assert_cue(&mut engine, None);
    }
}

#[test]
fn potion_cues_wait_for_standing_and_weightlessness_uses_the_short_cue() {
    for (kind, hp, flashes, song) in [
        (1, (3, 3), 2, ShortPotionMusic),
        (2, (4, 4), 5, LifePotionMusic),
        (3, (2, 3), 0, ShortPotionMusic),
    ] {
        let mut engine = drink(kind, 2);
        assert_eq!((engine.kid.hp, engine.kid.max_hp), hp);
        assert_eq!(engine.kid.flash_ticks, flashes);
        assert_eq!(engine.kid.weightless, if kind == 3 { 200 } else { 0 });
        for pose in [205, 201, 198, 15] {
            engine.tick();
            assert_eq!(engine.kid.posn, pose);
            assert_cue(&mut engine, (pose == 15).then_some(song));
        }
        assert_eq!(engine.video.flash_rgb, None);
        engine.tick();
        assert_cue(&mut engine, None);
    }
}

#[test]
fn stairs_select_the_level_specific_song_and_resume_without_an_extra_clock_tick() {
    for (level, song) in [
        (3, Some(UpstairsMusic)),
        (4, Some(ShadowDeathMusic)),
        (13, None),
    ] {
        let mut bp = common::flat_level();
        bp.set_tile(2, 1, EXIT, 172);
        let mut engine = common::play(level, bp);
        engine.levels.insert(level + 1, common::flat_level());
        engine.select_room(2);
        engine.input = InputState::from_bits(InputState::UP);
        for _ in 0..32 {
            engine.tick();
            engine.input = InputState::default();
            assert_eq!(engine.game.level_num, level);
            assert_cue(&mut engine, None);
        }
        assert_eq!(engine.kid.posn, 0, "level {level}");
        engine.tick();
        assert_cue(&mut engine, song);
        if song.is_some() {
            assert_eq!(engine.game.level_num, level);
            let time = (engine.remaining_ticks, engine.game.tick_count);
            engine.tick_music();
            engine.tick();
            assert_eq!((engine.remaining_ticks, engine.game.tick_count), time);
        }
        assert_eq!(engine.game.level_num, level + 1);
        assert_eq!(engine.view_mode == ViewMode::PrincessCutscene, level == 3);
        assert_cue(&mut engine, None);
    }
}
