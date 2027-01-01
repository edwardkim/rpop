//! Gameplay song selection and the end-of-frame gate (TOPCTRL.S SongCues).
use crate::audio::SoundId;
use crate::game::level::ROOM_COLS;
use crate::physics::SCRN_BOTTOM;
use crate::render::bgdata::{ROW_DY, TORCH_FLAME};
use crate::video::{BlitParams, HiresOp, fastlay, lay};
use crate::{Engine, ViewMode, char_table_refs};

fn still(pose: u8) -> bool {
    matches!(pose, 0 | 15 | 229 | 109 | 171 | 166 | 185 | 177 | 178)
}

impl Engine {
    /// SPECIALK.S:1052–1162 writes just one flame to the displayed page.
    /// The level, normal draw lists and saved backgrounds stay untouched.
    pub fn tick_music(&mut self) {
        if self.view_mode != ViewMode::Play || self.paused {
            return;
        }
        let Some((loc, phase)) = self.music_torches.burn(&mut self.rng) else {
            return;
        };
        let table = if self.current_is_palace() {
            "IMG.BGTAB1.PAL"
        } else {
            "IMG.BGTAB1.DUN"
        };
        let image = TORCH_FLAME[usize::from(phase)];
        let Some(flame) = self.image_tables.get(table).and_then(|t| t.get(image)) else {
            return;
        };
        // SETUPFLAME draws in the next column. LISTTORCHES checks
        // fredbuf+1 to protect the head of an actor in that column.
        let col = loc % ROOM_COLS + 1;
        let row = loc / ROOM_COLS;
        let x = col * 4 + 1;
        let y = usize::from(ROW_DY[row]) - 3 - 43;
        let guard = &self.guard;
        let covered = self.kid.covers_tile(col as i16, row as i16)
            || (guard.active
                && guard.room == self.kid.room
                && guard.covers_tile(
                    col as i16,
                    row as i16,
                    &char_table_refs(&self.image_tables, self.game.level_num, guard.char_id, true),
                ));
        let page = self.video.hgr_mut();
        if covered {
            let mut params = BlitParams::new(x as i16, y as i16, 0, HiresOp::Sta);
            params.clip.bottom = y as i16 - 4;
            lay(page, flame, params);
        } else {
            fastlay(page, flame, x, y, HiresOp::Sta);
        }
        self.video.present();
    }

    /// AUTO.S:1550–1558,1623–1659,1783–1804. The mirror and plunge
    /// warnings consume their one opportunity even if the song expires.
    pub(crate) fn room_song(&mut self, from: Option<u8>) {
        let kid = &self.kid;
        match (self.game.level_num, from, kid.last_cut_dir) {
            (13, Some(3), Some(1)) if !self.mover.exit_open => {
                self.audio.cue_song(SoundId::JaffarMusic, 25);
            }
            (4, Some(11), Some(0)) if kid.block_y == 0 && self.mover.exit_open => {
                self.warn_once();
            }
            (6, _, _) if kid.room == 1 && self.guard.active && self.guard.char_id == 1 => {
                self.warn_once();
            }
            _ => {}
        }
    }

    fn warn_once(&mut self) {
        // The original stores sentinel 77 in exitopen. Keep it separate
        // from the physical state of the exit in the port.
        if !self.danger_cued {
            self.danger_cued = true;
            self.audio.cue_song(SoundId::DangerMusic, 50);
        }
    }

    fn song_ready(&self, strength_changed: bool, leaving: bool) -> bool {
        let kid = &self.kid;
        let guard = &self.guard;
        // Kill0 maps a fall beyond the screen to the dead pose.
        let offscreen_death = !kid.alive && kid.y > SCRN_BOTTOM;
        let kid_ready = offscreen_death || (still(kid.posn) && (kid.posn != 0 || leaving));
        let opponent_ready = !guard.active || guard.room != kid.room || still(guard.posn);
        // The displayed frame still carries the final flash. TOPCTRL.S
        // flashoff has already decremented lightning when SongCues reads it.
        kid_ready
            && opponent_ready
            && !self.mover.fast_redraw
            && self.mover.mobs.is_empty()
            && kid.flash_ticks <= 1
            && guard.merge_flash_ticks <= 1
            && (guard.merge_timer < 0 || (guard.merge_timer == 0 && !strength_changed))
    }

    /// TOPCTRL.S:388–393 finishes effects before SongCues, including in the
    /// demo and on frames with no song. The host may drain many frames at once.
    pub(crate) fn finish_frame_audio(&mut self, strength_changed: bool, leaving: bool) -> bool {
        self.audio.playback();
        if self.game.level_num == 0 || !self.audio.song_pending() {
            return false;
        }
        let ready = self.song_ready(strength_changed, leaving);
        let Some(song) = self.audio.poll_song(ready) else {
            return false;
        };
        if let Some(bp) = &self.active_bp {
            self.music_torches.start(bp, self.kid.room, song);
        }
        self.kid.ctrl.clear_all_dirs();
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::SoundId::*;
    use crate::game::level::{BLUEPRINT_SIZE, Blueprint};
    use crate::render::bgdata::TORCH;
    use crate::video::ImageTable;

    #[test]
    fn readiness_checks_both_actors_the_last_flash_and_the_merge_timer() {
        let mut e = Engine::new();
        for pose in 0..=255 {
            e.kid.posn = pose;
            let ready = matches!(pose, 15 | 109 | 166 | 171 | 177 | 178 | 185 | 229);
            assert_eq!(e.song_ready(false, false), ready, "pose {pose}");
            assert_eq!(e.song_ready(false, true), ready || pose == 0);
        }
        e.kid.posn = 15;
        e.guard.active = true;
        e.guard.posn = 153;
        e.guard.room = e.kid.room;
        assert!(!e.song_ready(false, false));
        e.guard.room += 1;
        assert!(e.song_ready(false, false));
        e.guard.merge_flash_ticks = 2;
        assert!(!e.song_ready(false, false));
        e.guard.merge_flash_ticks = 1;
        assert!(e.song_ready(false, false));
        assert!(!e.song_ready(true, false));
        e.guard.merge_timer = 1;
        assert!(!e.song_ready(false, false));
        e.guard.merge_timer = -1;
        assert!(e.song_ready(true, false));
    }

    #[test]
    fn exit_replaces_a_warning_and_can_start_on_attempt_fifteen_but_not_sixteen() {
        for blocked in [14, 15] {
            let mut e = Engine::new();
            e.audio.cue_song(DangerMusic, 50);
            e.audio.cue_song(ExitOpenMusic, 15);
            e.kid.posn = 2;
            for _ in 0..blocked {
                assert!(!e.finish_frame_audio(false, false));
                assert!(e.audio.song_pending());
                assert!(e.take_audio_events().is_empty());
            }
            e.kid.posn = 15;
            e.kid.ctrl.clr_up = true;
            e.kid.ctrl.clr_btn = true;
            assert_eq!(e.finish_frame_audio(false, false), blocked == 14);
            assert_eq!(e.kid.ctrl.clr_up, blocked != 14);
            assert!(e.kid.ctrl.clr_btn);
            assert!(!e.audio.song_pending());
            let events = e.take_audio_events();
            assert_eq!(
                events,
                (blocked == 14).then_some(ExitOpenMusic as u8).as_slice()
            );
            assert!(!e.finish_frame_audio(false, false));
        }
    }

    #[test]
    fn demo_does_not_spend_a_warning_and_restart_retains_only_the_unplayed_warning() {
        let mut e = Engine::new();
        e.game.level_num = 0;
        e.kid.posn = 15;
        e.audio.cue_song(DangerMusic, 1);
        assert!(!e.finish_frame_audio(false, false));
        e.audio.restart();
        e.game.level_num = 1;
        assert!(e.finish_frame_audio(false, false));
        assert_eq!(e.take_audio_events(), [DangerMusic as u8]);
        e.audio.cue_song(GuardDefeatMusic, 25);
        e.audio.restart();
        assert!(!e.audio.song_pending());
    }

    #[test]
    fn burn_updates_one_flame_on_the_page_and_clips_the_part_above_the_kid() {
        let mut e = Engine::new();
        let mut bp = Blueprint::from_bytes(&[0; BLUEPRINT_SIZE]).unwrap();
        for loc in [1, 4, 9] {
            bp.set_tile(1, loc, TORCH, 0);
        }
        e.music_torches.start(&bp, 1, DangerMusic);
        // All flame IDs point to the same synthetic 1 x 8 sprite.
        let mut data = vec![100];
        for _ in 0..100 {
            data.extend_from_slice(&(0x6000u16 + 201).to_le_bytes());
        }
        data.extend_from_slice(&[1, 8]);
        data.extend_from_slice(&[0x9a; 8]);
        e.image_tables.insert(
            "IMG.BGTAB1.DUN".into(),
            ImageTable::from_bytes(&data).unwrap(),
        );
        e.kid.posn = 15;
        e.kid.fchar_y = 55;
        e.kid.top_block = 0;
        e.kid.left_block = 5;
        e.kid.right_block = 5;
        e.video.hgr_mut().clear(0x81);
        e.tick_music();
        let page = e.video.hgr_mut();
        // The far-right torch is outside the screen. The next one uses
        // BOTCUT = YCO - 4, an exclusive lower bound.
        assert_eq!(page.read_byte(21, 14), 0x9a);
        assert_eq!(page.read_byte(21, 15), 0x81);
        assert_eq!(page.read_byte(9, 19), 0x81);
        e.tick_music();
        let page = e.video.hgr_mut();
        assert_eq!(page.read_byte(9, 19), 0x9a);
        assert_eq!(page.read_byte(0, 0), 0x81);
    }
}
