//! Princess's Room cutscene playback (`PlayCut0`..`PlayCut8`) ported from `SUBS.S` and `GAMEBG.S`.
//!
//! Includes authentic `PMASK` (Princess face/hair AND-mask), `getglass` discrete hourglass states,
//! `PlayCut5` conditional branch, explicit `PlayCut0` glass states `0 -> 1` with 5-cycle white flash,
//! per-beat speed pacing, and distinct `TimerMusic`/`HeartbeatMusic`/`EmbraceMusic` cues.

use crate::anim::framedef::{FrameDef, get_frame_def};
use crate::anim::seqtable::*;
use crate::audio::{AudioQueue, SoundId};
use crate::game::character::Direction;
use crate::physics::{add_dir_x, frame_screen_x};
use crate::render::hud::{draw_princess_room_overlays, get_glass_state};
use crate::video::unpack::try_sng_expand;
use crate::video::{BlitParams, HgrPage, HiresOp, ImageTable, lay};

const FLOOR_Y: i16 = 151;

/// Lightweight cutscene actor driven by original `SEQTABLE.S` bytecode (`SUBS.S` `DoKid`/`DoShad`).
#[derive(Debug, Clone)]
pub struct CutActor {
    pub active: bool,
    pub char_id: u8, // 0 = Kid, 5 = Princess, 6 = Vizier, 24 = Mouse
    pub x: i16,
    pub y: i16,
    pub face: Direction,
    pub posn: u8,
    pub seq_ptr: u16,
    pub frame: FrameDef,
}

impl Default for CutActor {
    fn default() -> Self {
        Self {
            active: false,
            char_id: 0,
            x: 120,
            y: FLOOR_Y,
            face: Direction::Left,
            posn: 0,
            seq_ptr: 0,
            frame: FrameDef::default(),
        }
    }
}

impl CutActor {
    fn spawn(&mut self, char_id: u8, x: i16, y: i16, face: Direction, seq_id: u8) {
        self.active = true;
        self.char_id = char_id;
        self.x = x;
        self.y = y;
        self.face = face;
        self.jump_seq(seq_id);
        self.step();
    }

    fn hide(&mut self) {
        self.active = false;
        self.posn = 0;
    }

    fn jump_seq(&mut self, seq_id: u8) {
        if let Some(ptr) = seq_entrypoint(seq_id) {
            self.seq_ptr = ptr;
        }
    }

    fn read_byte(&mut self) -> u8 {
        let idx = usize::from(self.seq_ptr);
        self.seq_ptr = self.seq_ptr.wrapping_add(1);
        SEQ_BYTES.get(idx).copied().unwrap_or(0)
    }

    fn step(&mut self) {
        if !self.active {
            return;
        }
        for _ in 0..32 {
            let b = self.read_byte();
            match b {
                OP_CHX => {
                    let dx = self.read_byte() as i8;
                    self.x = add_dir_x(self.x, self.face, i16::from(dx));
                }
                OP_CHY => {
                    let dy = self.read_byte() as i8;
                    self.y += i16::from(dy);
                }
                OP_ABOUTFACE => {
                    self.face = match self.face {
                        Direction::Left => Direction::Right,
                        Direction::Right => Direction::Left,
                    };
                }
                OP_GOTO => {
                    let lo = self.read_byte();
                    let hi = self.read_byte();
                    self.seq_ptr = u16::from_le_bytes([lo, hi]);
                }
                OP_ACT | OP_EFFECT | OP_TAP => {
                    let _ = self.read_byte();
                }
                OP_SETFALL | OP_IFWTLESS => {
                    let _ = self.read_byte();
                    let _ = self.read_byte();
                }
                OP_UP | OP_DOWN | OP_DIE | OP_JARU | OP_JARD | OP_NEXTLEVEL => {}
                frame_id => {
                    self.posn = frame_id;
                    self.frame = get_frame_def(self.char_id, frame_id);
                    return;
                }
            }
        }
    }

    fn screen_y(&self) -> i16 {
        self.y + i16::from(self.frame.dy)
    }

    fn placement(&self, op: HiresOp) -> BlitParams {
        let px = frame_screen_x(self.x, self.face, self.frame);
        // MLAY subtracts the image width from the right edge itself.
        BlitParams::new(
            px.div_euclid(7),
            self.screen_y(),
            px.rem_euclid(7) as u8,
            op,
        )
        .mirrored(self.face == Direction::Right)
    }

    // SUBS.S:987–996 adds PMASK to the mid list before FAST sorts either body.
    fn mask_princess(&self, page: &mut HgrPage, table: &ImageTable) {
        let (image, dy) = match self.posn {
            19 => (0x2c, -4),
            1 | 18 => (0x22, -33),
            _ => return,
        };
        if let Some(mask) = table.get(image) {
            let mut params = self.placement(HiresOp::And);
            params.yco += dy;
            lay(page, mask, params);
        }
    }

    fn blit(&self, page: &mut HgrPage, tables: &[Option<&ImageTable>; 7]) {
        if !self.active || self.posn == 0 {
            return;
        }
        let (index, image) = self.frame.decode_image();
        if let Some(Some(table)) = tables.get(usize::from(index))
            && let Some(sprite) = table.get(image)
        {
            lay(page, sprite, self.placement(HiresOp::Mask));
        }
    }
}

/// Active cutscene choreographer implementing `SUBS.S` `PlayCut0`..`PlayCut8`.
#[derive(Debug, Clone)]
pub struct CutsceneState {
    pub cut_id: u8,
    /// Completed scripted play frames. Silent substitutes advance the actors separately.
    pub frame: u16,
    pub duration: u16,
    /// Optional explicit hourglass state override (`0 -> 1` in Cut 0, `8` in Cut 6); `None` uses `get_glass_state`.
    pub glass_override: Option<usize>,
    pub show_hourglass: bool,
    pub sand_flowing: bool,
    pub flash_on: bool,
    cue: Option<SoundId>,
    playing: bool,
    silent_frames: u8,
    torch_steps: u64,
    pub princess: CutActor,
    /// Vizier (`Cut 0`), Kid (`Cut 7`), or Mouse (`Cut 4`/`7`/`8`).
    pub companion: CutActor,
    pub auto_return: bool,
    pub finished: bool,
}

impl Default for CutsceneState {
    fn default() -> Self {
        let mut s = Self {
            cut_id: 0,
            frame: 0,
            duration: 0,
            glass_override: None,
            show_hourglass: false,
            sand_flowing: false,
            flash_on: false,
            cue: None,
            playing: false,
            silent_frames: 0,
            torch_steps: 0,
            princess: CutActor::default(),
            companion: CutActor::default(),
            auto_return: false,
            finished: false,
        };
        s.start(0, false, 3600);
        s
    }
}

impl CutsceneState {
    /// Returns whether this cutscene uses Side A (`IMG.CHTAB6.A` + `IMG.CHTAB7`) vs Side B (`IMG.CHTAB6.B`).
    pub const fn uses_side_a(&self) -> bool {
        self.cut_id == 0
    }

    pub const fn title(&self) -> &'static str {
        match self.cut_id {
            0 => "Cut 0: Vizier's Ultimatum (Side A · CHTAB6.A + CHTAB7)",
            1 => "Cut 1: Princess Waiting (Side B · CHTAB6.B)",
            2 => "Cut 2: Princess Resting (Side B · CHTAB6.B)",
            3 => "Cut 3: Sands Running Out (Side B · CHTAB6.B)",
            4 => "Cut 4: Mouse Returns (Side B · CHTAB6.B + CHTAB2)",
            5 => "Cut 5: Approaching Danger (Side B · CHTAB6.B)",
            6 => "Cut 6: Time Expired (Side B · CHTAB6.B)",
            7 => "Cut 7: Happy Ending — Embrace (Side B · CHTAB6.B + Kid + Mouse)",
            8 => "Cut 8: Princess Sends Mouse (Side B · CHTAB6.B + CHTAB2)",
            _ => "Princess's Room",
        }
    }

    /// Initializes cutscene `cut_id` (`0..=8`) using exact starting coordinates from `SUBS.S:1040-1178`.
    pub fn start(&mut self, cut_id: u8, auto_return: bool, remaining_seconds: u32) {
        // `PlayCut5` (`SUBS.S:590-595`): if >= 6 min left (`getglass < 7`) during gameplay, play Cut 1
        let effective_id = if cut_id == 5 && auto_return && get_glass_state(remaining_seconds) < 7 {
            1
        } else {
            cut_id.min(8)
        };

        self.cut_id = effective_id;
        self.frame = 0;
        self.flash_on = false;
        self.glass_override = None;
        self.cue = None;
        self.playing = false;
        self.silent_frames = 0;
        self.torch_steps = 0;
        self.auto_return = auto_return;
        self.finished = false;
        self.princess.hide();
        self.companion.hide();

        self.show_hourglass = !matches!(self.cut_id, 0 | 7);
        self.sand_flowing = self.show_hourglass && self.cut_id != 6;
        // Sum of the explicit play calls, excluding PlaySongX/I substitutes.
        self.duration = [145, 2, 2, 2, 72, 14, 102, 74, 60][usize::from(self.cut_id)];
        match self.cut_id {
            0 => {
                self.glass_override = Some(0);
                self.princess
                    .spawn(5, 120, FLOOR_Y, Direction::Left, SEQ_PSTAND);
                self.companion
                    .spawn(6, 197, FLOOR_Y, Direction::Left, SEQ_VSTAND);
            }
            1 | 3 => self
                .princess
                .spawn(5, 120, FLOOR_Y, Direction::Right, SEQ_PSTAND),
            2 => self
                .princess
                .spawn(5, 89, FLOOR_Y, Direction::Left, SEQ_PLIE),
            4 => {
                self.princess
                    .spawn(5, 142, FLOOR_Y + 3, Direction::Right, SEQ_PSTAND);
                self.companion
                    .spawn(24, 199, FLOOR_Y + 1, Direction::Left, SEQ_MSCURRY);
            }
            5 => self
                .princess
                .spawn(5, 160, FLOOR_Y, Direction::Left, SEQ_PSTAND),
            6 => self.glass_override = Some(8),
            7 => self
                .princess
                .spawn(5, 136, FLOOR_Y - 2, Direction::Left, SEQ_PWAITING),
            8 => {
                self.princess
                    .spawn(5, 130, FLOOR_Y + 3, Direction::Left, SEQ_PSTROKE);
                self.companion
                    .spawn(24, 144, FLOOR_Y + 1, Direction::Left, SEQ_MSTOP);
            }
            _ => unreachable!(),
        }
    }

    /// SPEED for the next play call. PlaySongI's silent frames use the
    /// speed at the call site, before the next write to SPEED.
    pub fn speed(&self) -> u8 {
        match (self.cut_id, self.frame) {
            (0, 16..=82 | 89..=144) => 7,
            (0, 88) if self.silent_frames == 0 => 7,
            (6, _) => 22,
            (7, _) => 8,
            _ => 12,
        }
    }

    /// SUBS.S PAUSE adds about 1,295 CPU cycles per outer iteration.
    /// Keep the host's 12 Hz baseline at SPEED 12 and vary only this delay.
    pub fn frame_ms(&self) -> f64 {
        let speed = if self.playing { 12 } else { self.speed() };
        1000.0 / crate::TARGET_TICK_HZ + (f64::from(speed) - 12.0) * 1295.0 / 1023.0
    }

    pub fn wait_cue(&self) -> Option<SoundId> {
        self.cue
    }

    pub fn playing(&self) -> bool {
        self.playing
    }

    /// A host can confirm a recording between frames. Once it has started,
    /// stopping it must never run the silent substitute as well.
    pub fn set_playing(&mut self, playing: bool) {
        if self.cue.is_some() {
            self.playing = playing;
            if playing {
                self.silent_frames = 0;
            }
        }
    }

    /// SUBS.S:464–757. Each song follows the indicated number of completed
    /// frames. X supplies the extra play count when playback is unavailable.
    fn song_after_frame(&self) -> Option<(SoundId, u8)> {
        use SoundId::*;
        Some(match (self.cut_id, self.frame) {
            (0, 2) => (PrincessMusic, 8),
            (0, 16) => (PrincessDoorOpen, 0),
            (0, 31) => (JaffarMusic, 12),
            (0, 69) => (BuildupMusic, 25),
            (0, 88) => (MagicMusic, 8),
            (0, 145) => (StartTimerMusic, 20),
            (1 | 3, 2) => (TimerMusic, 50),
            (2 | 5, 2) | (8, 60) => (HeartbeatMusic, 50),
            (5, 14) => (DangerMusic, 20),
            (6, 2) => (TragicEndMusic, 0),
            (7, 32) => (EmbraceMusic, 0),
            _ => return None,
        })
    }

    /// Changes to sequence pointers precede the first NextFrame of each block.
    fn before_frame(&mut self) {
        match (self.cut_id, self.frame) {
            (0, 8) | (5, 3) => self.princess.jump_seq(SEQ_PALERT),
            (0, 22 | 36) => self.companion.jump_seq(SEQ_VAPPROACH),
            (0, 28 | 66) => self.companion.jump_seq(SEQ_VSTOP),
            (0, 70) => self.companion.jump_seq(SEQ_VRAISE),
            (0, 71) => self.princess.jump_seq(SEQ_PBACK),
            (0, 84..=88) => {
                self.show_hourglass = true;
                self.flash_on = true;
            }
            (0, 89) => self.companion.jump_seq(SEQ_VEXIT),
            (0, 106) => self.glass_override = Some(1),
            (0, 118) => self.princess.jump_seq(SEQ_PSLUMP),
            (4, 6) => self.princess.jump_seq(SEQ_PCROUCH),
            (4, 15) => self.companion.jump_seq(SEQ_MRAISE),
            (7, 9) => self
                .companion
                .spawn(0, 198, FLOOR_Y - 2, Direction::Left, SEQ_STARTRUN),
            (7, 17) => self.princess.jump_seq(SEQ_PEMBRACE),
            (7, 22) => self.companion.jump_seq(SEQ_RUNSTOP),
            (7, 24) => self.companion.hide(),
            (7, 33) => self
                .companion
                .spawn(24, 199, FLOOR_Y - 2, Direction::Left, SEQ_MSCURRY),
            (7, 45) => self.companion.jump_seq(SEQ_MCLIMB),
            (8, 21) => self.companion.jump_seq(SEQ_MLEAVE),
            (8, 41) => self.princess.jump_seq(SEQ_PRISE),
            _ => {}
        }
    }

    pub fn tick(&mut self, audio: &mut AudioQueue) {
        self.flash_on = false;
        if self.finished {
            return;
        }
        if self.playing {
            // PlaySong/I burns just one torch, twinkles stars and flows sand.
            self.torch_steps = self.torch_steps.wrapping_add(1);
            return;
        }
        self.cue = None;
        let scripted = self.silent_frames == 0;
        if scripted {
            if self.frame == self.duration {
                self.finished = true;
                return;
            }
            self.frame += 1;
            self.before_frame();
        } else {
            self.silent_frames -= 1;
        }
        self.companion.step();
        self.princess.step();
        self.torch_steps = self.torch_steps.wrapping_add(2);

        if scripted {
            match (self.cut_id, self.frame) {
                (0, 88) => self.sand_flowing = true,
                (8, 60) => self.companion.hide(),
                _ => {}
            }
            if let Some((id, extra)) = self.song_after_frame() {
                audio.push(id);
                self.cue = Some(id);
                self.silent_frames = extra;
            }
        }
        self.finished =
            self.frame == self.duration && self.cue.is_none() && self.silent_frames == 0;
    }

    /// Renders `PAC.PROOM` backdrop, animated torches/stars/hourglass, cutscene actors
    /// (`Princess` + `PMASK`, `Vizier`/`Kid`/`Mouse`), and foreground `ORA` bedpost.
    pub fn render(
        &self,
        page: &mut HgrPage,
        packed_proom: Option<&[u8]>,
        ch_tables: &[Option<&ImageTable>; 7],
        remaining_seconds: u32,
        tick_count: u64,
    ) {
        *page = packed_proom.and_then(try_sng_expand).unwrap_or_default();

        let glass_state = self
            .glass_override
            .unwrap_or_else(|| get_glass_state(remaining_seconds));

        let ch6 = ch_tables[5];
        if let Some(t6) = ch6 {
            draw_princess_room_overlays(
                page,
                t6,
                glass_state,
                tick_count,
                self.torch_steps,
                self.show_hourglass,
                self.sand_flowing,
                false,
            );
        }

        if self.princess.active
            && let Some(table) = ch6
        {
            self.princess.mask_princess(page, table);
        }

        // Both use TypeKid at index 30. FRAMEADV.S:2182–2206 draws the
        // larger Y first and keeps the companion first when the feet align.
        let mut actors = [&self.companion, &self.princess];
        if self.princess.screen_y() > self.companion.screen_y() {
            actors.reverse();
        }
        for actor in actors {
            actor.blit(page, ch_tables);
        }

        if let Some(t6) = ch6 {
            draw_princess_room_overlays(
                page,
                t6,
                glass_state,
                tick_count,
                self.torch_steps,
                false,
                false,
                true,
            );
        }
    }
}
