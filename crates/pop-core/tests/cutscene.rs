//! SUBS.S PlayCut0..8. A frame is one call to NextFrame, independent of the host clock.
use pop_core::audio::{AudioQueue, SoundId::*};
use pop_core::cutscene::CutsceneState;
use pop_core::input::InputState;
use pop_core::{Engine, ViewMode};

#[test]
fn silent_cuts_run_the_exact_substitute_counts_and_emit_each_cue_once() {
    let mut cut = CutsceneState::default();
    let mut audio = AudioQueue::new();
    for (id, duration, cues) in [
        (
            0,
            218,
            vec![
                (2, PrincessMusic),
                (24, PrincessDoorOpen),
                (39, JaffarMusic),
                (89, BuildupMusic),
                (133, MagicMusic),
                (198, StartTimerMusic),
            ],
        ),
        (1, 52, vec![(2, TimerMusic)]),
        (2, 52, vec![(2, HeartbeatMusic)]),
        (3, 52, vec![(2, TimerMusic)]),
        (4, 72, vec![]),
        (5, 84, vec![(2, HeartbeatMusic), (64, DangerMusic)]),
        (6, 102, vec![(2, TragicEndMusic)]),
        (7, 74, vec![(32, EmbraceMusic)]),
        (8, 110, vec![(60, HeartbeatMusic)]),
    ] {
        cut.start(id, true, 300);
        for tick in 1..=duration {
            assert!(!cut.finished, "cut {id} finished before tick {tick}");
            cut.tick(&mut audio);
            let cue = cues.iter().find(|c| c.0 == tick).map(|c| c.1);
            assert_eq!(cut.wait_cue(), cue, "cut {id}, tick {tick}");
            assert_eq!(audio.drain_bytes(), cue.map(|c| c as u8).as_slice());
        }
        assert!(cut.finished, "cut {id} did not finish");
        assert_eq!(cut.frame, cut.duration);
    }
}

#[test]
fn intro_speed_switches_around_the_door_flash_and_exit_with_playback() {
    let mut cut = CutsceneState::default();
    let mut audio = AudioQueue::new();
    let mut cues = Vec::new();
    for frame in 1..=145 {
        let speed = if matches!(frame, 17..=83 | 89..=145) {
            7
        } else {
            12
        };
        assert_eq!(cut.speed(), speed, "next frame {frame}");
        cut.tick(&mut audio);
        assert_eq!(cut.frame, frame);
        assert_eq!(cut.flash_on, (84..=88).contains(&frame));
        assert_eq!(cut.show_hourglass, frame >= 84);
        assert_eq!(cut.glass_override, Some(usize::from(frame >= 106)));
        assert_eq!(cut.sand_flowing, frame >= 88);
        match frame {
            8 => assert_eq!(cut.princess.posn, 2),
            22 | 36 => assert_eq!(cut.companion.posn, 48),
            28 | 66 => assert_eq!(cut.companion.posn, 55),
            70 => assert_eq!(cut.companion.posn, 85),
            89 => assert_eq!(cut.companion.posn, 77),
            118 => assert_eq!(cut.princess.posn, 1),
            _ => {}
        }
        if let Some(cue) = cut.wait_cue() {
            cues.push((frame, cue));
            assert_eq!(audio.drain_bytes(), [cue as u8]);
            cut.set_playing(true);
            let actors = (cut.companion.seq_ptr, cut.princess.seq_ptr);
            for _ in 0..64 {
                cut.tick(&mut audio);
                assert_eq!(cut.frame, frame);
                assert_eq!((cut.companion.seq_ptr, cut.princess.seq_ptr), actors);
                assert!(!cut.flash_on && !cut.finished);
                assert!(audio.drain_bytes().is_empty());
            }
            cut.set_playing(false);
        }
    }
    assert_eq!(
        cues,
        [
            (2, PrincessMusic),
            (16, PrincessDoorOpen),
            (31, JaffarMusic),
            (69, BuildupMusic),
            (88, MagicMusic),
            (145, StartTimerMusic)
        ]
    );
    cut.tick(&mut audio);
    assert!(cut.finished);
}

#[test]
fn silent_magic_keeps_speed_twelve_until_the_last_extra_frame() {
    let mut cut = CutsceneState::default();
    let mut audio = AudioQueue::new();
    for tick in 1..=218 {
        let speed = if matches!(tick, 25..=128 | 142..=198) {
            7
        } else {
            12
        };
        assert_eq!(cut.speed(), speed, "tick {tick}");
        cut.tick(&mut audio);
        assert_eq!(cut.flash_on, (129..=133).contains(&tick));
    }
}

#[test]
fn embrace_finishes_before_the_mouse_runs_in_and_climbs() {
    let mut cut = CutsceneState::default();
    let mut audio = AudioQueue::new();
    cut.start(7, true, 600);
    assert_eq!(cut.speed(), 8);
    assert!(cut.frame_ms() < 1000.0 / 12.0);
    for frame in 1..=74 {
        cut.tick(&mut audio);
        assert_eq!(cut.frame, frame);
        match frame {
            1..=8 | 24..=32 => assert!(!cut.companion.active),
            9..=23 => assert!(cut.companion.active && cut.companion.char_id == 0),
            33..=74 => assert!(cut.companion.active && cut.companion.char_id == 24),
            _ => unreachable!(),
        }
        match frame {
            17 => assert_eq!(cut.princess.posn, 21),
            24 => assert_eq!(cut.princess.posn, 28),
            32 => {
                assert_eq!(audio.drain_bytes(), [EmbraceMusic as u8]);
                cut.set_playing(true);
                for _ in 0..120 {
                    cut.tick(&mut audio);
                    assert_eq!(cut.frame, 32);
                    assert_eq!(cut.princess.posn, 33);
                    assert!(!cut.companion.active);
                }
                cut.set_playing(false);
            }
            45 => assert_eq!(cut.companion.posn, 186),
            _ => {}
        }
    }
    assert!(cut.finished && audio.drain_bytes().is_empty());
    cut.start(6, true, 0);
    assert_eq!(cut.speed(), 22);
    assert!(cut.frame_ms() > 1000.0 / 12.0);
    assert_eq!(cut.glass_override, Some(8));
    assert!(!cut.sand_flowing);
}

#[test]
fn ominous_checks_the_glass_and_interrupting_one_song_preserves_the_second() {
    let mut engine = Engine::new();
    engine.cutscene.start(5, true, 301);
    assert_eq!(engine.current_cutscene(), 1);
    engine.cutscene.start(5, true, 300);
    engine.set_view_mode(ViewMode::PrincessCutscene);
    assert_eq!(engine.current_cutscene(), 5);
    engine.tick();
    engine.tick();
    assert_eq!(engine.music_wait_cue(), Some(HeartbeatMusic));
    engine.cutscene.set_playing(true);
    engine.set_input(InputState::KEY_PRESS);
    engine.tick();
    assert_eq!(engine.cutscene.princess.posn, 2);
    assert_eq!(engine.cutscene.frame, 3);
    for _ in 0..11 {
        engine.tick();
    }
    assert_eq!(engine.music_wait_cue(), Some(DangerMusic));
    engine.cutscene.set_playing(true);
    engine.tick();
    assert_eq!(engine.view_mode, ViewMode::PrincessCutscene);
    engine.cutscene.set_playing(false);
    engine.tick();
    assert_eq!(engine.view_mode, ViewMode::Play);
}

#[test]
fn the_two_mouse_scenes_change_sequences_after_the_specified_play_blocks() {
    let mut cut = CutsceneState::default();
    let mut audio = AudioQueue::new();
    cut.start(4, true, 600);
    for frame in 1..=15 {
        cut.tick(&mut audio);
        if frame == 8 {
            assert_eq!(cut.princess.posn, 47);
        }
    }
    assert_eq!(cut.companion.posn, 188);
    cut.start(8, true, 600);
    for frame in 1..=60 {
        cut.tick(&mut audio);
        assert_eq!(cut.companion.active, frame < 60);
        match frame {
            21 => assert_eq!(cut.companion.posn, 186),
            41 => assert_eq!(cut.princess.posn, 37),
            _ => {}
        }
    }
    assert_eq!(audio.drain_bytes(), [HeartbeatMusic as u8]);
}

#[test]
fn overlapping_actors_use_frame_height_then_keep_the_princess_in_front_on_ties() {
    use pop_core::anim::FrameDef;
    use pop_core::game::character::Direction;
    use pop_core::physics::SCRN_LEFT;
    use pop_core::video::{HgrPage, ImageTable};

    // Two overlapping, two-line sprites. Each masks the other's single dot.
    let images = ImageTable::from_bytes(&[
        2, 7, 0x60, 11, 0x60, 15, 0x60, 1, 2, 0x81, 0x81, 1, 2, 0x82, 0x82,
    ])
    .unwrap();
    let mut tables = [None; 7];
    tables[0] = Some(&images);
    let mut cut = CutsceneState::default();
    cut.start(4, false, 600);
    for actor in [&mut cut.princess, &mut cut.companion] {
        actor.x = SCRN_LEFT + 7;
        actor.y = 100;
        actor.face = Direction::Left;
    }
    cut.princess.frame = FrameDef::new(1, 0, 0, 1, 0);
    let mut page = HgrPage::new();
    for (dy, expected) in [(0, 0x82), (1, 0x81)] {
        cut.companion.frame = FrameDef::new(2, 0, 0, dy, 0);
        cut.render(&mut page, None, &tables, 600, 0);
        assert_eq!(page.read_byte(2, 100), expected, "companion dy {dy}");
    }
}
