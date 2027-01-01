//! `pop-core`: Platform-independent Rust port of Jordan Mechner's
//! Prince of Persia (Apple II, 1989).

pub mod anim;
pub mod audio;
pub mod combat;
pub mod cutscene;
mod death;
pub mod demo;
pub mod game;
pub mod input;
mod music;
pub mod objects;
pub mod physics;
pub mod render;
mod save;
mod timer;
pub mod title;
pub mod video;

use audio::{AudioQueue, SoundId};
use combat::{
    GuardState, Rng, compute_enemy_alert, demo_kid_fight_input, level_guard_table_name,
    resolve_sword_combat_with_frame,
};
use cutscene::CutsceneState;
use death::{DeathAction, DeathState};
use demo::DemoPlayback;
use game::GameState;
use game::level::{Blueprint, NUM_ROOMS};
use input::{InputState, Joystick, KeyPress};
use objects::MoverState;
use physics::KidState;
use render::{
    AdjacentRooms, DrawLists, draw_continue_banner, draw_level_banner, draw_strength_meters,
    draw_time_left_banner, init_blueprint_objects, level_is_palace,
};
use std::collections::BTreeMap;
use title::{TitleScreen, TitleState};
use video::{
    BlitParams, HGR_BYTES_PER_LINE, HiresOp, ImageTable, PeelBuffer, SCREEN_HEIGHT, SCREEN_WIDTH,
    Video, VideoMode, fastblack, lay,
};

/// Browser simulation cadence. The in-game clock counts 725 frames per minute.
pub const TARGET_TICK_HZ: f64 = 12.0;

pub use timer::{INITIAL_TIMER_TICKS, MINUTE_TICKS};

#[derive(Clone, Copy, PartialEq, Eq)]
enum TimeRequest {
    Automatic,
    Manual,
    Vizier,
}

/// Active engine presentation mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum ViewMode {
    /// Playable Prince of Persia (all 14 levels, timer, HUD, gadgets, Guard AI & combat).
    #[default]
    Play = 0,
    /// Free Room Explorer without Kid physics.
    RoomExplorer = 1,
    /// Interactive `HIRES.S` single-sprite blitter inspector.
    SpriteShowcase = 2,
    /// Princess's Room cutscene (`UNPACK.S` `SNGEXPAND` on `PAC.PROOM` + `GAMEBG.S` overlays).
    PrincessCutscene = 3,
    /// Full Apple II Title / Prologue / Credits / Victory Epilogue (`MASTER.S:686-915`).
    TitleScreen = 4,
}

impl ViewMode {
    pub const fn from_u8(v: u8) -> Self {
        match v {
            1 => Self::RoomExplorer,
            2 => Self::SpriteShowcase,
            3 => Self::PrincessCutscene,
            4 => Self::TitleScreen,
            _ => Self::Play,
        }
    }
}

/// Optional tileset override for Room / Play rendering.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum TilesetOverride {
    #[default]
    Auto = 0,
    Dungeon = 1,
    Palace = 2,
}

impl TilesetOverride {
    pub const fn from_u8(v: u8) -> Self {
        match v {
            1 => Self::Dungeon,
            2 => Self::Palace,
            _ => Self::Auto,
        }
    }
}

/// Interactive Phase 1 sprite blitter inspection state.
#[derive(Debug, Clone)]
pub struct SpriteShowcase {
    pub active_table: String,
    pub image_id: u8,
    pub pixel_x: i16,
    pub yco: i16,
    pub mirror: bool,
    pub op: HiresOp,
    pub animate: bool,
    pub show_backdrop: bool,
}

impl Default for SpriteShowcase {
    fn default() -> Self {
        Self {
            active_table: String::new(),
            image_id: 1,
            pixel_x: 112,
            yco: 136,
            mirror: false,
            op: HiresOp::Mask,
            animate: false,
            show_backdrop: true,
        }
    }
}

/// Top-level emulator/engine instance driving simulation, video, and audio.
pub struct Engine {
    pub video: Video,
    pub game: GameState,
    pub kid: KidState,
    pub guard: GuardState,
    pub mover: MoverState,
    pub rng: Rng,
    pub input: InputState,
    pub joystick: Joystick,
    pub audio: AudioQueue,
    music_torches: objects::MusicTorches,
    pub image_tables: BTreeMap<String, ImageTable>,
    pub packed_screens: BTreeMap<String, Vec<u8>>,
    /// Pristine level blueprints loaded from `LEVEL0..14` (`bluecopy` in aux l.c.).
    pub levels: BTreeMap<u8, Blueprint>,
    /// Working mutable blueprint for the currently active level (`blueprnt`).
    pub active_bp: Option<Blueprint>,
    pub draw_lists: DrawLists,
    pub peel: PeelBuffer,
    pub view_mode: ViewMode,
    pub tileset_override: TilesetOverride,
    pub showcase: SpriteShowcase,

    // Phase 5: 60-minute game timer, banners, pause, cutscenes, demo playback, persistence & victory state
    pub title: TitleState,
    title_framebuffer: bool,
    pub cutscene: CutsceneState,
    pub demo: DemoPlayback,
    pub orig_strength: u8,
    pub level3_milestone: bool,
    pub attract_mode: bool,
    /// Frames until the final KEEPTIME request, including the five-frame delay.
    pub remaining_ticks: u32,
    /// Byte offset in SPECIALK.S timetable. Saved independently of elapsed time.
    pub next_time_msg: u8,
    overtime_ticks: u16,
    clock_read_zero: bool,
    time_request: Option<TimeRequest>,
    pub paused: bool,
    pub won: bool,
    pub time_up: bool,
    pub level_banner_ticks: u16,
    pub time_banner_ticks: u16,
    skip_level_banner: bool,
    death: DeathState,
    danger_cued: bool,
    leaving_after_song: bool,

    kid_spawned: bool,
    prev_input: InputState,
}

impl Default for Engine {
    fn default() -> Self {
        Self::new()
    }
}

impl Engine {
    pub fn new() -> Self {
        let mut engine = Self {
            video: Video::new(),
            game: GameState {
                level_num: 1,
                current_room: 1,
                ..GameState::default()
            },
            kid: KidState::default(),
            guard: GuardState::default(),
            mover: MoverState::new(),
            rng: Rng::default(),
            input: InputState::default(),
            joystick: Joystick::default(),
            audio: AudioQueue::new(),
            music_torches: objects::MusicTorches::default(),
            image_tables: BTreeMap::new(),
            packed_screens: BTreeMap::new(),
            levels: BTreeMap::new(),
            active_bp: None,
            draw_lists: DrawLists::new(),
            peel: PeelBuffer::new(),
            view_mode: ViewMode::Play,
            tileset_override: TilesetOverride::Auto,
            showcase: SpriteShowcase::default(),
            title: TitleState::default(),
            title_framebuffer: false,
            cutscene: CutsceneState::default(),
            demo: DemoPlayback::default(),
            orig_strength: 3,
            level3_milestone: false,
            attract_mode: false,
            remaining_ticks: INITIAL_TIMER_TICKS,
            next_time_msg: 0,
            overtime_ticks: 0,
            clock_read_zero: false,
            time_request: None,
            paused: false,
            won: false,
            time_up: false,
            level_banner_ticks: 0,
            time_banner_ticks: 0,
            skip_level_banner: false,
            death: DeathState::default(),
            danger_cued: false,
            leaving_after_song: false,
            kid_spawned: false,
            prev_input: InputState::default(),
        };
        engine.render_frame();
        engine.video.present();
        engine
    }

    /// Loads an Apple II `IMG.*` binary table by name (e.g. `"IMG.CHTAB1"`).
    pub fn load_image_table(&mut self, name: &str, bytes: &[u8]) -> Result<usize, String> {
        let table = ImageTable::from_bytes(bytes)?;
        let count = table.len();
        self.image_tables.insert(name.to_string(), table);
        if self.showcase.active_table.is_empty() {
            self.showcase.active_table = name.to_string();
            self.showcase.image_id = 1;
        }
        self.render_frame();
        self.video.present();
        Ok(count)
    }

    /// Loads a packed Apple II screen (e.g. `"PAC.PROOM"`).
    pub fn load_packed_screen(&mut self, name: &str, bytes: &[u8]) {
        self.packed_screens.insert(name.to_string(), bytes.to_vec());
        if self.view_mode == ViewMode::TitleScreen {
            self.render_frame();
            self.video.present();
        }
        self.render_frame();
        self.video.present();
    }

    /// Loads an Apple II `LEVEL0`..`LEVEL14` blueprint and initializes gadget states (`GETINITOBJ`).
    pub fn load_level(&mut self, level_num: u8, bytes: &[u8]) -> Result<u8, String> {
        let mut bp = Blueprint::from_bytes(bytes).map_err(str::to_string)?;
        init_blueprint_objects(&mut bp);
        let start_room = bp.kid_start_scrn.clamp(1, NUM_ROOMS as u8);
        self.levels.insert(level_num, bp);
        if level_num == self.game.level_num {
            self.game.current_room = start_room;
            // Room setup for the preview must not advance the RNG for a
            // later demo or a new game.
            let rng = self.rng.clone();
            self.spawn_level();
            self.rng = rng;
        }
        self.render_frame();
        self.video.present();
        Ok(start_room)
    }

    /// Starts a fresh 60-minute new game from Level 1.
    pub fn new_game(&mut self) {
        self.demo.stop();
        self.remaining_ticks = INITIAL_TIMER_TICKS;
        self.overtime_ticks = 0;
        self.clock_read_zero = false;
        self.next_time_msg = 0;
        self.orig_strength = 3;
        self.level3_milestone = false;
        self.attract_mode = false;
        self.skip_level_banner = false;
        self.paused = false;
        self.won = false;
        self.time_up = false;
        self.view_mode = ViewMode::Play;
        self.video.mode = VideoMode::Hgr;
        self.select_level(1);
        // TOPCTRL.S StartGame, only for a new run.
        self.audio.cue_song(SoundId::DangerMusic, 25);
    }

    /// Starts the full Apple II Attract Loop (`MASTER.S:686-885`):
    /// The silent title reprise leads directly into the LEVEL0 demo.
    pub fn start_attract_mode(&mut self) {
        self.music_torches.clear();
        self.audio.clear_effects();
        self.audio.clear_song();
        self.leaving_after_song = false;
        self.attract_mode = true;
        self.won = false;
        self.time_up = false;
        self.paused = false;
        self.view_mode = ViewMode::TitleScreen;
        self.video.mode = VideoMode::Dhgr;
        let rem = self.remaining_seconds();
        self.title
            .start(TitleScreen::MainBackground, rem, &mut self.audio);
        self.render_frame();
        self.video.present();
    }

    /// Displays a specific Title/Prologue/Credits/Epilogue screen (`0..=8`).
    pub fn select_title_screen(&mut self, screen_id: u8) {
        self.attract_mode = false;
        self.won = false;
        self.time_up = false;
        self.paused = false;
        self.view_mode = ViewMode::TitleScreen;
        self.video.mode = VideoMode::Dhgr;
        let rem = self.remaining_seconds();
        self.title
            .start(TitleScreen::from_u8(screen_id.min(8)), rem, &mut self.audio);
        self.render_frame();
        self.video.present();
    }

    pub const fn view_mode_id(&self) -> u8 {
        self.view_mode as u8
    }

    pub const fn title_screen_id(&self) -> u8 {
        self.title.screen as u8
    }

    /// Packed DHGR pages and blackout take precedence over a supplemental atlas.
    pub fn title_uses_framebuffer(&self) -> bool {
        self.view_mode == ViewMode::TitleScreen && self.title_framebuffer
    }

    pub fn title_fade_alpha(&self) -> u8 {
        self.title.fade_alpha()
    }

    pub fn title_wipe_progress(&self) -> u8 {
        self.title.wipe_progress()
    }

    /// `DOSAVEGAME` (`MISC.S:743-766`): exports compact save string when `level >= 3`,
    /// otherwise emits `SoundId::Splat` and returns `None`.
    pub fn export_save_state(&mut self) -> Option<String> {
        if self.game.level_num < 3 || self.game.level_num > 14 {
            self.audio.play_direct(SoundId::Splat);
            return None;
        }
        let save = save::Save {
            level: self.game.level_num,
            strength: self.orig_strength,
            elapsed: self.elapsed_frames(),
            next_message: self.next_time_msg,
        };
        Some(save.encode())
    }

    /// `ResumeGame` (`TOPCTRL.S:170-217`, `Ctrl-L`): loads a saved game string and resumes play.
    pub fn import_save_state(&mut self, data: &str) -> bool {
        let Some(save) = save::Save::decode(data) else {
            return false;
        };
        if !self.levels.contains_key(&save.level) {
            return false;
        }
        self.orig_strength = save.strength;
        self.remaining_ticks = INITIAL_TIMER_TICKS.saturating_sub(u32::from(save.elapsed));
        self.overtime_ticks = save.elapsed.saturating_sub(INITIAL_TIMER_TICKS as u16);
        self.clock_read_zero = false;
        self.next_time_msg = save.next_message;
        self.level3_milestone = false;
        self.skip_level_banner = false;
        self.attract_mode = false;
        self.won = false;
        self.time_up = false;
        self.paused = false;
        self.view_mode = ViewMode::Play;
        self.video.mode = VideoMode::Hgr;
        self.select_level(save.level);
        self.time_request = Some(TimeRequest::Automatic);
        true
    }

    /// Advances exactly one gameplay tick while paused (`SINGSTEP` in `SPECIALK.S:138-158`).
    pub fn step_frame(&mut self) {
        if self.view_mode == ViewMode::Play && self.paused && !self.time_up {
            self.input.take_keypress(self.prev_input);
            self.tick_with_key(Some(KeyPress::Escape));
        }
    }

    /// The browser waits only for cues that actually started playback.
    pub fn music_wait_cue(&self) -> Option<SoundId> {
        match self.view_mode {
            ViewMode::Play => self.music_torches.cue,
            ViewMode::PrincessCutscene => self.cutscene.wait_cue(),
            ViewMode::TitleScreen if self.won => self.title.screen.entry_music(),
            _ => None,
        }
    }

    /// Display the normal page after a flash without advancing either actor.
    pub fn finish_cutscene_flash(&mut self) -> bool {
        if self.view_mode != ViewMode::PrincessCutscene || !self.cutscene.flash_on {
            return false;
        }
        self.cutscene.flash_on = false;
        self.video.flash_rgb = None;
        self.video.present();
        true
    }

    pub fn epilogue_playing(&mut self) {
        if self.view_mode == ViewMode::TitleScreen
            && self.won
            && self.title.screen == TitleScreen::Epilog
        {
            self.title.epilogue_playing();
        }
    }

    /// Restart requested by the player, including the browser's direct restart button.
    pub fn respawn_kid(&mut self) {
        if !self.last_chance_spent() {
            self.spawn_level();
        }
    }

    fn last_chance_spent(&self) -> bool {
        matches!(self.game.level_num, 13 | 14) && self.clock_expired() && !self.kid.alive
    }

    fn clock_expired(&self) -> bool {
        self.remaining_ticks == 0 || self.clock_read_zero
    }

    /// New level and saved-game initialization must not inherit the previous death.
    fn spawn_level(&mut self) {
        let Some(mut bp) = self.levels.get(&self.game.level_num).cloned() else {
            return;
        };
        self.mover.clear();
        self.music_torches.clear();
        self.guard.reset_level();
        self.death = DeathState::default();
        self.audio.restart();
        self.leaving_after_song = false;
        self.danger_cued = false;
        self.paused = false;
        self.won = false;
        self.video.inverted = false;
        self.video.flash_rgb = None;
        self.level_banner_ticks =
            if self.game.level_num == 0 || self.game.level_num == 14 || self.skip_level_banner {
                0
            } else {
                timer::BANNER_TICKS
            };
        self.skip_level_banner = false;
        self.time_banner_ticks = 0;

        let ch = char_table_refs(&self.image_tables, self.game.level_num, 0, true);
        // SUBS.S:1540–1545 pushes a plate on level 1. The first PLAYBACK
        // follows NextFrame and includes any sounds left by STARTKID.
        let kid = KidState::spawn_for_level(
            &mut bp,
            self.game.level_num,
            self.orig_strength,
            self.level3_milestone,
            &ch,
            &mut self.mover,
            &mut self.audio,
        );
        self.game.current_room = kid.room;
        self.mover.enter_room(
            &mut bp,
            self.game.level_num,
            kid.room,
            kid.block_y,
            &mut self.rng,
        );
        self.guard
            .spawn_for_room(&bp, self.game.level_num, kid.room);
        self.active_bp = Some(bp);
        self.kid = kid;
        self.kid_spawned = true;
        if self.game.level_num == 0 {
            self.demo.start();
        } else {
            self.demo.stop();
            self.room_song(None);
        }
    }

    /// Starts `LEVEL0` attract-mode auto-demo (`DemoProg1` in `SUBS.S:1194`).
    pub fn start_demo(&mut self) {
        self.attract_mode = false;
        self.view_mode = ViewMode::Play;
        self.video.mode = VideoMode::Hgr;
        self.select_level(0);
    }

    /// Switches to `PrincessCutscene` mode and plays cutscene `cut_id` (`0..=8`).
    pub fn select_cutscene(&mut self, cut_id: u8) {
        self.audio.clear_effects();
        self.attract_mode = false;
        self.won = false;
        self.time_up = false;
        self.paused = false;
        self.view_mode = ViewMode::PrincessCutscene;
        self.video.mode = VideoMode::Hgr;
        let rem = self.remaining_seconds();
        self.cutscene.start(cut_id, false, rem);
        self.render_frame();
        self.video.present();
    }

    pub const fn current_cutscene(&self) -> u8 {
        self.cutscene.cut_id
    }

    /// Switches active level and spawns Kid at that level's `kid_start_scrn`.
    pub fn select_level(&mut self, level_num: u8) -> u8 {
        self.audio.clear_song();
        self.music_torches.clear();
        self.leaving_after_song = false;
        if self.game.level_num != level_num {
            self.level3_milestone = false;
        }
        self.time_request = None;
        self.game.level_num = level_num;
        if let Some(bp) = self.levels.get(&level_num) {
            self.game.current_room = bp.kid_start_scrn.clamp(1, NUM_ROOMS as u8);
            self.spawn_level();
        }
        self.render_frame();
        self.video.present();
        self.game.current_room
    }

    /// Queue the same time request as Space, behind any active message.
    pub fn show_time_banner(&mut self) {
        if self.kid.alive {
            self.time_request = Some(TimeRequest::Manual);
        }
    }

    /// Direct pause control for hosts. Escape single-steps through `tick`.
    pub fn toggle_pause(&mut self) -> bool {
        if self.view_mode == ViewMode::Play {
            self.paused = !self.paused;
        }
        self.paused
    }

    /// Returns remaining seconds on the 60-minute game timer.
    pub const fn remaining_seconds(&self) -> u32 {
        timer::remaining_seconds(self.remaining_ticks)
    }

    pub fn continue_visible(&self) -> bool {
        self.view_mode == ViewMode::Play && !self.kid.alive && self.death.visible()
    }

    /// Switches active room (`1..=24`) within the current level.
    pub fn select_room(&mut self, room: u8) {
        self.game.current_room = room.clamp(1, NUM_ROOMS as u8);
        if self.view_mode == ViewMode::Play {
            self.teleport_kid_to_room(self.game.current_room);
        }
        self.render_frame();
        self.video.present();
    }

    fn teleport_kid_to_room(&mut self, room: u8) {
        self.music_torches.clear();
        self.audio.clear_effects();
        if self.active_bp.is_none() {
            self.active_bp = self.levels.get(&self.game.level_num).cloned();
        }
        let Some(bp) = self.active_bp.as_mut() else {
            return;
        };
        let mut target = (5i16, 1i16);
        'search: for by in 0..3i16 {
            for bx in 1..9i16 {
                let hit = physics::rdblock(bp, room, bx, by);
                if !physics::is_space(hit.obj_id) && physics::barrier_code(hit.obj_id) == 0 {
                    target = (bx, by);
                    break 'search;
                }
            }
        }
        let entering = self.kid.room != room;
        self.kid.room = room;
        self.kid.block_x = target.0;
        self.kid.block_y = target.1;
        self.kid.x = physics::block_edge(target.0) + physics::ANGLE + 7;
        self.kid.y = physics::floor_y_for(target.1);
        self.kid.vel_x = 0;
        self.kid.vel_y = 0;
        self.kid.alive = true;
        self.death = DeathState::default();
        self.leaving_after_song = false;
        self.audio.clear_song();
        self.kid.went_upstairs = false;
        self.kid.hp = self.kid.max_hp;
        self.kid.sword_drawn = 0;
        self.kid.jump_seq(anim::seqtable::SEQ_STAND);
        let mut dummy_audio = AudioQueue::new();
        self.kid.anim_char(&mut dummy_audio);
        self.kid.setup_char();
        self.kid.reread_blocks();

        if entering {
            self.mover.enter_room(
                bp,
                self.game.level_num,
                room,
                self.kid.block_y,
                &mut self.rng,
            );
        } else {
            self.mover
                .trigger_slicers_on_row(bp, room, self.kid.block_y);
        }
        self.guard.spawn_for_room(bp, self.game.level_num, room);

        let ch = char_table_refs(
            &self.image_tables,
            self.game.level_num,
            self.guard.char_id,
            true,
        );
        self.kid.get_edges(&ch);
        self.kid.reset_cd_buffers();
        self.room_song(None);
    }

    /// Attempts to step into an adjacent room (`0`=Left, `1`=Right, `2`=Up, `3`=Down).
    pub fn step_room(&mut self, dir: u8) -> u8 {
        let bp_opt = self
            .active_bp
            .as_ref()
            .or_else(|| self.levels.get(&self.game.level_num));
        if let Some(bp) = bp_opt {
            let adj = AdjacentRooms::for_room(bp, self.game.current_room);
            let next = match dir {
                0 => adj.left,
                1 => adj.right,
                2 => adj.above,
                3 => adj.below,
                _ => 0,
            };
            if next >= 1 && usize::from(next) <= NUM_ROOMS {
                self.game.current_room = next;
                if self.view_mode == ViewMode::Play {
                    self.teleport_kid_to_room(next);
                }
                self.audio.play_direct(SoundId::Footstep);
                self.render_frame();
                self.video.present();
            } else {
                self.audio.play_direct(SoundId::BumpWall);
            }
        }
        self.game.current_room
    }

    pub fn set_view_mode(&mut self, mode: ViewMode) {
        self.view_mode = mode;
        self.video.mode = if mode == ViewMode::TitleScreen {
            VideoMode::Dhgr
        } else {
            VideoMode::Hgr
        };
        if mode == ViewMode::Play && !self.kid_spawned {
            self.respawn_kid();
        }
        self.render_frame();
        self.video.present();
    }

    pub fn set_tileset_override(&mut self, ov: TilesetOverride) {
        self.tileset_override = ov;
        self.render_frame();
        self.video.present();
    }

    pub fn configure_showcase(
        &mut self,
        table_name: &str,
        image_id: u8,
        mirror: bool,
        op: HiresOp,
        animate: bool,
        show_backdrop: bool,
    ) {
        if self.image_tables.contains_key(table_name) {
            self.showcase.active_table = table_name.to_string();
            let max_id = self.image_tables[table_name].len().min(255) as u8;
            self.showcase.image_id = image_id.clamp(1, max_id.max(1));
        }
        self.showcase.mirror = mirror;
        self.showcase.op = op;
        self.showcase.animate = animate;
        self.showcase.show_backdrop = show_backdrop;
        self.render_frame();
        self.video.present();
    }

    pub fn set_input(&mut self, mask: u16) {
        self.input = InputState::from_bits(mask);
    }

    fn step_showcase(&mut self) {
        let count = self.active_sprite_count().min(255) as u8;
        if count > 0 {
            self.showcase.image_id = self.showcase.image_id % count + 1;
        }
    }

    pub fn set_video_mode(&mut self, mode: VideoMode) {
        self.video.mode = mode;
        self.render_frame();
        self.video.present();
    }

    pub fn set_color_mode(&mut self, color: bool) {
        self.video.color_mode = color;
        self.video.present();
    }

    /// Polls the keyboard and advances one simulation frame unless waiting in KEYS.
    pub fn tick(&mut self) {
        let key = self.input.take_keypress(self.prev_input);
        self.tick_with_key(key);
    }

    fn tick_with_key(&mut self, mut key: Option<KeyPress>) {
        // TOPCTRL.S:393–401 completes the old frame after the song,
        // before sampling the next level's controls or ticking its clock.
        if self.view_mode == ViewMode::Play && self.leaving_after_song {
            self.leaving_after_song = false;
            self.music_torches.clear();
            self.advance_level(false);
            self.prev_input = self.input;
            self.render_frame();
            self.video.present();
            return;
        }

        let mut controls = self.input;
        // MASTER.S EPILOG clears the keyboard strobe after blackout.
        // A held key or joystick button cannot dismiss the final screen.
        if self.view_mode == ViewMode::TitleScreen
            && self.won
            && self.title.screen == TitleScreen::Blackout
        {
            self.prev_input = self.input;
            if key.is_some() {
                self.start_attract_mode();
            }
            return;
        }
        // GRAFIX.S MUSICKEYS also runs inside PlaySongI during the intro.
        // Keep accepting Escape after playback ends while the screen is frozen.
        if self.attract_mode
            && (self.view_mode == ViewMode::TitleScreen
                || (self.view_mode == ViewMode::PrincessCutscene
                    && (self.cutscene.playing() || self.paused)))
        {
            if key == Some(KeyPress::Escape) {
                self.paused = !self.paused;
                self.prev_input = self.input;
                return;
            }
            if self.paused && key.is_none() {
                self.prev_input = self.input;
                return;
            }
        }
        if self.view_mode == ViewMode::Play {
            // SPECIALK.S KEYS/LegitKeys waits inside the current frame. Leave
            // the displayed page, flash phase and simulation untouched.
            match (self.paused, key) {
                (false, Some(KeyPress::Escape)) | (true, None) => {
                    self.paused = true;
                    self.prev_input = self.input;
                    return;
                }
                (true, Some(press)) => {
                    // Both single-step and resume consume the keyboard strobe.
                    // The controller still reads the action button separately.
                    self.paused = press == KeyPress::Escape;
                    key = None;
                    controls = self.input.buttons();
                }
                (false, _) => {}
            }
        }
        self.game.tick_count = self.game.tick_count.wrapping_add(1);

        match self.view_mode {
            ViewMode::Play => {
                if key == Some(KeyPress::ShowTime) {
                    self.show_time_banner();
                }
                if key == Some(KeyPress::Restart)
                    && self.game.level_num != 0
                    && !self.last_chance_spent()
                {
                    if self.time_up || self.won {
                        self.new_game();
                    } else {
                        self.respawn_kid();
                    }
                } else if !self.time_up {
                    if !self.kid_spawned {
                        self.respawn_kid();
                    }
                    // STROBE reads paddles after KEYS, even on a single step.
                    self.tick_gameplay(self.joystick.controls(controls), key);
                }
            }
            ViewMode::RoomExplorer => {
                if self.input.left() && !self.prev_input.left() {
                    self.step_room(0);
                } else if self.input.right() && !self.prev_input.right() {
                    self.step_room(1);
                } else if self.input.up() && !self.prev_input.up() {
                    self.step_room(2);
                } else if self.input.down() && !self.prev_input.down() {
                    self.step_room(3);
                }
            }
            ViewMode::SpriteShowcase => {
                if self.input.left() {
                    self.showcase.pixel_x = (self.showcase.pixel_x - 3).max(-28);
                    self.showcase.mirror = true;
                }
                if self.input.right() {
                    self.showcase.pixel_x = (self.showcase.pixel_x + 3).min(308);
                    self.showcase.mirror = false;
                }
                if self.input.up() {
                    self.showcase.yco = (self.showcase.yco - 4).max(16);
                }
                if self.input.down() {
                    self.showcase.yco = (self.showcase.yco + 4).min(210);
                }
                if self.input.action() && !self.prev_input.action() {
                    self.audio.play_direct(SoundId::SwordClash);
                    self.step_showcase();
                }
                // A manual step can coincide with the animation's next frame.
                if self.showcase.animate && self.game.tick_count.is_multiple_of(2) {
                    self.step_showcase();
                }
            }
            ViewMode::PrincessCutscene => {
                let rem = self.remaining_seconds();
                // Allow cycling Cut 0..8 with Left/Right in interactive preview mode
                if !self.cutscene.auto_return && !self.won && !self.time_up {
                    if self.input.left() && !self.prev_input.left() {
                        let prev = if self.cutscene.cut_id == 0 {
                            8
                        } else {
                            self.cutscene.cut_id - 1
                        };
                        self.cutscene.start(prev, false, rem);
                    } else if self.input.right() && !self.prev_input.right() {
                        let next = (self.cutscene.cut_id + 1) % 9;
                        self.cutscene.start(next, false, rem);
                    }
                }

                // Enter/click and the existing skip controls leave the whole
                // cut. An ordinary key during PlaySong only ends that song.
                let skip = (self.input.action() && !self.prev_input.action())
                    || matches!(key, Some(KeyPress::Restart | KeyPress::ShowTime))
                    || (self.attract_mode && key == Some(KeyPress::Other));
                if skip || (!self.attract_mode && key.is_some()) {
                    self.cutscene.set_playing(false);
                }
                if !skip {
                    self.cutscene.tick(&mut self.audio);
                }
                if skip || (self.cutscene.auto_return && self.cutscene.finished) {
                    if self.attract_mode {
                        if skip {
                            self.new_game();
                        } else {
                            // The second prologue card precedes SilentTitle.
                            self.view_mode = ViewMode::TitleScreen;
                            self.video.mode = VideoMode::Dhgr;
                            self.title.start(TitleScreen::Prolog2, rem, &mut self.audio);
                        }
                    } else if self.won {
                        // TOPCTRL.S YouWin always returns from Cut 7 to EPILOG.
                        self.view_mode = ViewMode::TitleScreen;
                        self.video.mode = VideoMode::Dhgr;
                        self.title.start(TitleScreen::Epilog, rem, &mut self.audio);
                    } else if self.time_up {
                        if skip {
                            self.new_game();
                        } else {
                            self.start_attract_mode();
                        }
                    } else {
                        self.view_mode = ViewMode::Play;
                        self.video.mode = VideoMode::Hgr;
                    }
                } else if self.cutscene.finished && !self.won && !self.time_up {
                    let id = self.cutscene.cut_id;
                    self.cutscene.start(id, false, rem);
                }
            }
            ViewMode::TitleScreen => {
                let start_game = (self.input.action() && !self.prev_input.action())
                    || matches!(key, Some(KeyPress::Restart | KeyPress::ShowTime))
                    || (self.attract_mode && key.is_some());
                // PlaySongNI and pauseNI cannot be skipped. Only manual
                // preview navigates backward and forward with the arrows.
                let preview = !self.won && !self.attract_mode;
                if !self.won && start_game {
                    self.new_game();
                } else if preview && self.input.right() && !self.prev_input.right() {
                    self.advance_title_screen();
                } else if preview && self.input.left() && !self.prev_input.left() {
                    let cur = self.title.screen as u8;
                    let prev = if cur == 0 { 8 } else { cur - 1 };
                    let rem = self.remaining_seconds();
                    self.title
                        .start(TitleScreen::from_u8(prev), rem, &mut self.audio);
                } else {
                    let static_page = self.title.wipe_progress() == 255;
                    self.title.tick();
                    if self.title.finished {
                        self.advance_title_screen();
                    } else if static_page {
                        // A complete DHGR card stays in video memory until
                        // the next page switch. Do not decompress it at 12 Hz.
                        self.prev_input = self.input;
                        return;
                    }
                }
            }
        }
        self.prev_input = self.input;

        self.render_frame();
        self.video.present();
    }

    fn start_timeout_cutscene(&mut self) {
        self.audio.clear_effects();
        self.time_up = true;
        self.paused = false;
        self.view_mode = ViewMode::PrincessCutscene;
        self.video.mode = VideoMode::Hgr;
        self.cutscene.start(6, true, 0);
    }

    fn elapsed_frames(&self) -> u16 {
        (INITIAL_TIMER_TICKS.saturating_sub(self.remaining_ticks) as u16)
            .saturating_add(self.overtime_ticks)
    }

    /// TOPCTRL.S NextFrame calls KEEPTIME after combat and room changes.
    /// The original counter keeps advancing during the last chance on level 13.
    fn keep_time(&mut self) {
        let level = self.game.level_num;
        self.level_banner_ticks = self.level_banner_ticks.saturating_sub(1);
        self.time_banner_ticks = self.time_banner_ticks.saturating_sub(1);
        if !self.kid.alive || level == 0 {
            return;
        }
        let busy = self.level_banner_ticks > 0 || self.time_banner_ticks > 0;
        if level < 14 && !(level == 13 && self.mover.exit_open) {
            if self.remaining_ticks > 0 {
                self.remaining_ticks -= 1;
            } else {
                self.overtime_ticks =
                    (self.overtime_ticks + 1).min(u16::MAX - INITIAL_TIMER_TICKS as u16);
            }
            if timer::request_due(self.elapsed_frames(), &mut self.next_time_msg, busy) {
                self.time_request = Some(TimeRequest::Automatic);
            }
        }

        // SUBS.S SHOWTIME retains the request throughout the final minute.
        let Some(request) = self.time_request else {
            return;
        };
        // SHOWTIME calls GETMINLEFT even while a banner is busy. A request
        // can reveal zero minutes and seconds before the scheduled timeout.
        self.clock_read_zero = u32::from(self.elapsed_frames()) > timer::HOUR_TICKS;
        let seconds = self.remaining_seconds();
        if seconds == 0 && request == TimeRequest::Automatic {
            return;
        }
        if level < 14 && (1..=60).contains(&seconds) {
            if seconds == 1 {
                self.time_request = None;
                self.time_banner_ticks = 0;
            } else if self.level_banner_ticks == 0 {
                self.time_request = Some(TimeRequest::Automatic);
                self.time_banner_ticks = 1;
            }
        } else if !busy {
            self.time_request = None;
            self.time_banner_ticks = if request == TimeRequest::Vizier {
                timer::VIZIER_BANNER_TICKS
            } else {
                timer::BANNER_TICKS
            };
        }
    }

    fn tick_gameplay(&mut self, controls: InputState, key: Option<KeyPress>) {
        self.music_torches.clear();
        let is_palace = self.current_is_palace();
        let clock_expired = self.clock_expired();
        let Some(bp) = self.active_bp.as_mut() else {
            return;
        };
        let level_num = self.game.level_num;
        // TOPCTRL.S MainLoop advances RND even on frames without combat.
        self.rng.next_u8();

        // TOPCTRL.S MainLoop checks DEMOKEYS after RND but before NextFrame.
        // Both the direct demo and the title loop jump to START with level 1.
        if level_num == 0 && (key.is_some() || controls.action()) {
            self.new_game();
            return;
        }

        let prev_room = self.kid.room;
        let mover = &mut self.mover;
        let audio = &mut self.audio;

        // 1. Advance falling floors and dungeon gadgets before both characters.
        self.guard.alert_heard |= mover.tick(bp, level_num, &self.kid, is_palace, audio);
        objects::animate_room_tiles(bp, self.kid.room, &mut self.rng);

        // 2. Trigger level-specific special events & falling-slab crush check (`checkcrush`)
        // Keep the previous character poses until CtrlPlayer accepts this frame.
        let mut kid = self.kid.clone();
        let mut guard = self.guard.clone();

        mover.check_crush_kid(level_num, &mut kid, audio);
        guard.tick_special_events(bp, level_num, &mut kid, mover, audio);
        guard.check_unholy(level_num, &mut kid, audio);

        // 3. Compute EnemyAlert line-of-sight
        let enemy_alert = compute_enemy_alert(bp, level_num, &kid, &guard);

        // 4. Advance Kid. DemoCtrl writes joystick flags directly, bypassing
        // the keyboard tap buffer so Ctr immediately cancels a previous Back.
        let effective_input = if level_num == 0 && self.demo.active {
            kid.ctrl = Default::default();
            if guard.demo_guard_killed {
                InputState::from_bits(match kid.face {
                    game::character::Direction::Right => InputState::RIGHT,
                    game::character::Direction::Left => InputState::LEFT,
                })
            } else if kid.sword_drawn == 2 {
                // CTRL.S DemoCtrl selects KidProg (10) and its opponent (11).
                guard.prog = 11;
                demo_kid_fight_input(&kid, &guard, enemy_alert, &mut self.rng)
            } else {
                self.demo.next_input(kid.face)
            }
        } else {
            controls
        };
        let ch = char_table_refs(&self.image_tables, level_num, guard.char_id, true);
        let bridge_active = guard.phantom_bridge_active();
        // CtrlPlayer sees the pose before AnimChar advances to the next one.
        if death::settled(&kid) {
            match self
                .death
                .tick(&kid, &guard, clock_expired, controls.action(), audio)
            {
                DeathAction::Restart => return self.respawn_kid(),
                DeathAction::Attract => return self.start_attract_mode(),
                DeathAction::TimeUp => return self.start_timeout_cutscene(),
                DeathAction::Wait => {}
            }
        }
        kid.advance(
            bp,
            level_num,
            bridge_active,
            effective_input,
            &mut guard,
            enemy_alert,
            mover,
            &ch,
            audio,
        );

        // COLL.S GoneUpstairs runs inside the Kid's sequence interpreter.
        if kid.went_upstairs && level_num != 13 {
            let cue = if level_num == 4 {
                SoundId::ShadowDeathMusic
            } else {
                SoundId::UpstairsMusic
            };
            audio.cue_song(cue, 25);
        }

        // 5. Advance active Guard / Shadow / Skeleton / Mouse AI (`DoShad`)
        let loaded_frame = guard.tick_with_tables(
            bp,
            level_num,
            &mut kid,
            enemy_alert,
            mover,
            &mut self.rng,
            &ch,
            audio,
        );

        // 6. Resolve sword clashes, parries, stabs & Level 12 `UNHOLY` mutual death
        resolve_sword_combat_with_frame(
            bp,
            level_num,
            &mut kid,
            &mut guard,
            loaded_frame,
            &mut self.rng,
            &ch,
            audio,
        );
        guard.check_unholy(level_num, &mut kid, audio);
        if guard.finish_vizier_defeat(bp, mover, audio) {
            self.time_request = Some(TimeRequest::Vizier);
        }

        // TOPCTRL.S NextFrame resolves combat before CUTCHECK and PrepCut.
        let room_changed = kid.cut_check(bp, level_num, &ch);
        if kid.level3_milestone_hit {
            self.level3_milestone = true;
            self.orig_strength = kid.max_hp;
        }

        // Changes to the meters precede ADDGUARD. Spawning the next room's
        // opponent is not a hit and must not delay the entrance cue.
        let strength_changed = kid.hp != self.kid.hp || guard.hp != self.guard.hp;
        if room_changed {
            mover.enter_room(bp, level_num, kid.room, kid.block_y, &mut self.rng);
            guard.on_room_cut(bp, level_num, prev_room, kid.room, kid.last_cut_dir);
        }
        self.guard = guard;
        self.game.current_room = kid.room.clamp(1, NUM_ROOMS as u8);
        let next_level_triggered = kid.went_upstairs;
        let reached_princess = level_num == 14 && kid.room == 5;
        // TOPCTRL.S checks the first 20 lines after 8-bit Y wraps. With a
        // signed coordinate, detect passage through that window even if a
        // single fast fall step skips over all 20 lines.
        let level6_plunge = level_num == 6 && kid.room == 1 && kid.action == 4 && kid.y >= 256;
        let level12_exit = level_num == 12 && kid.room == 23;
        let demo_finished = level_num == 0 && (self.demo.ended || kid.room == 24 || !kid.alive);
        self.kid = kid;
        if room_changed {
            self.room_song(Some(prev_room));
        }

        if demo_finished {
            if self.attract_mode {
                self.start_attract_mode();
            } else {
                self.respawn_kid();
            }
            return;
        }

        // The direct transition from room 23 jumps to LoadNext1 before KEEPTIME.
        if !level12_exit {
            self.keep_time();
            if (1..13).contains(&level_num) && self.clock_expired() {
                self.start_timeout_cutscene();
                return;
            }
        }
        if !self.kid.alive {
            // An interrupted run can otherwise loop without reaching a death pose.
            if (1..=14).contains(&self.kid.posn) {
                self.kid.jump_seq(anim::seqtable::SEQ_DROPDEAD);
            }
            self.finish_frame_audio(strength_changed, false);
            return;
        }

        // 7. Victory (`TOPCTRL.S:1052`: Level 14 Room 5 -> Happy Ending Cut #7 -> Epilog!)
        if reached_princess {
            self.audio.clear_effects();
            self.won = true;
            self.view_mode = ViewMode::PrincessCutscene;
            self.video.mode = VideoMode::Hgr;
            let rem = self.remaining_seconds();
            self.cutscene.start(7, true, rem);
            return;
        }

        // Level 12 jumps directly to LoadNext1. Otherwise SongCues runs
        // before the game leaves the room, even for the final stair pose.
        if level12_exit {
            self.advance_level(true);
            return;
        }
        let leaving = next_level_triggered || level6_plunge;
        let started = self.finish_frame_audio(strength_changed, leaving);
        if leaving {
            if started {
                self.leaving_after_song = true;
            } else {
                self.advance_level(false);
            }
        }
    }

    fn advance_level(&mut self, level12_exit: bool) {
        let level_num = self.game.level_num;
        // Persist `MaxKidStr -> origstrength` across level transitions (`TOPCTRL.S:421-422`)!
        self.orig_strength = self.kid.max_hp;
        let next_lvl = if level_num < 14 { level_num + 1 } else { 1 };
        if level_num == 12 && next_lvl == 13 {
            self.skip_level_banner = true;
        }
        if self.levels.contains_key(&next_lvl) {
            let pending = self.time_request;
            self.select_level(next_lvl);
            // LoadNext1 bypasses the new request, retaining a live countdown.
            self.time_request = if next_lvl == 14 || level12_exit {
                pending
            } else {
                Some(TimeRequest::Automatic)
            };
            // Authentic Princess intermission cutscenes (`TOPCTRL.S:456-467`)
            let cut_opt = match next_lvl {
                2 => Some(1),
                4 => Some(2),
                6 => Some(3),
                8 => Some(8),
                9 => Some(4),
                12 => Some(5),
                _ => None,
            };
            if let Some(cut_id) = cut_opt {
                let rem = self.remaining_seconds();
                self.view_mode = ViewMode::PrincessCutscene;
                self.cutscene.start(cut_id, true, rem);
            }
        } else {
            self.respawn_kid();
        }
    }

    pub const fn screen_width(&self) -> usize {
        SCREEN_WIDTH
    }

    pub const fn screen_height(&self) -> usize {
        SCREEN_HEIGHT
    }

    pub fn framebuffer(&self) -> &[u8] {
        self.video.rgba()
    }

    /// Drains completed frames in chronological order, each in playback order.
    pub fn take_audio_events(&mut self) -> Vec<u8> {
        self.audio.drain_completed()
    }

    pub fn active_sprite_count(&self) -> usize {
        self.image_tables
            .get(&self.showcase.active_table)
            .map_or(0, ImageTable::len)
    }

    pub fn active_image_id(&self) -> u8 {
        self.showcase.image_id
    }

    pub fn current_level(&self) -> u8 {
        self.game.level_num
    }

    pub fn current_room(&self) -> u8 {
        self.game.current_room
    }

    pub fn current_is_palace(&self) -> bool {
        match self.tileset_override {
            TilesetOverride::Auto => level_is_palace(self.game.level_num),
            TilesetOverride::Dungeon => false,
            TilesetOverride::Palace => true,
        }
    }

    pub fn debug_summary(&self) -> String {
        let mode = match self.video.mode {
            VideoMode::Hgr => "HGR",
            VideoMode::Dhgr => "DHGR",
        };
        let chroma = if self.video.color_mode {
            "NTSC"
        } else {
            "Mono"
        };
        let secs = self.remaining_seconds();
        let time_str = format!("{:02}:{:02}", secs / 60, secs % 60);

        match self.view_mode {
            ViewMode::Play => {
                let sword_tag = if self.kid.sword_drawn == 2 {
                    " [EN GARDE]"
                } else if self.kid.has_sword {
                    " [SWORD]"
                } else {
                    ""
                };
                let demo_tag = if self.game.level_num == 0 && self.demo.active {
                    " [AUTO DEMO]"
                } else {
                    ""
                };
                let guard_tag = if self.guard.active && self.guard.alive {
                    let kind = match self.guard.char_id {
                        1 => "Shadow",
                        3 => "Vizier",
                        4 => "Skeleton",
                        24 => "Mouse",
                        _ => "Guard",
                    };
                    format!(" · {kind} HP:{}", self.guard.hp)
                } else {
                    String::new()
                };
                let state_tag = if self.paused {
                    " [PAUSED]".to_string()
                } else if self.continue_visible() {
                    " [DEAD — Shift/R]".to_string()
                } else if !self.kid.alive {
                    " [DEAD]".to_string()
                } else {
                    format!(" · HP {}/{}", self.kid.hp, self.kid.max_hp)
                };
                format!(
                    "LEVEL{}{demo_tag} · Room {:2} · Time {time_str}{sword_tag}{state_tag}{guard_tag} | {mode}/{chroma}",
                    self.game.level_num, self.kid.room
                )
            }
            ViewMode::PrincessCutscene => {
                let tag = if self.won {
                    "VICTORY! Cut 7 — Press Shift to continue to the epilogue"
                } else if self.time_up {
                    "TIME EXPIRED — Cut 6 — Press Shift/R for New Game"
                } else {
                    self.cutscene.title()
                };
                format!("{tag} · Time {time_str} | {mode}/{chroma}")
            }
            ViewMode::TitleScreen => {
                let tag = self.title.screen.label();
                if self.paused {
                    format!("{tag} [PAUSED] | {mode}/{chroma}")
                } else if self.title.screen == TitleScreen::Epilog {
                    format!("{tag} · Time Left {time_str} | {mode}/{chroma}")
                } else {
                    format!("{tag} | {mode}/{chroma}")
                }
            }
            ViewMode::RoomExplorer => {
                let bp_opt = self
                    .active_bp
                    .as_ref()
                    .or_else(|| self.levels.get(&self.game.level_num));
                if let Some(bp) = bp_opt {
                    let adj = AdjacentRooms::for_room(bp, self.game.current_room);
                    let style = if self.current_is_palace() {
                        "Palace"
                    } else {
                        "Dungeon"
                    };
                    let start_tag = if self.game.current_room == bp.kid_start_scrn {
                        " [START]"
                    } else {
                        ""
                    };
                    return format!(
                        "LEVEL{} ({style}) · Room {:2}/24{start_tag} | Links L:{} R:{} U:{} D:{} | {mode}/{chroma}",
                        self.game.level_num,
                        self.game.current_room,
                        fmt_room(adj.left),
                        fmt_room(adj.right),
                        fmt_room(adj.above),
                        fmt_room(adj.below),
                    );
                }
                format!("Room Explorer | Waiting for assets ({mode}/{chroma})")
            }
            ViewMode::SpriteShowcase => {
                if let Some(table) = self.image_tables.get(&self.showcase.active_table)
                    && let Some(sp) = table.get(self.showcase.image_id)
                {
                    let xco = self.showcase.pixel_x.div_euclid(7);
                    let offset = self.showcase.pixel_x.rem_euclid(7);
                    return format!(
                        "{} #{}/{} ({}x{}px) | xco={} off={} yco={} | {:?}{} | {mode}/{chroma}",
                        self.showcase.active_table,
                        self.showcase.image_id,
                        table.len(),
                        usize::from(sp.width) * 7,
                        sp.height,
                        xco,
                        offset,
                        self.showcase.yco,
                        self.showcase.op,
                        if self.showcase.mirror { " MIRROR" } else { "" },
                    );
                }
                format!(
                    "Tick: {} | Mode: {mode}/{chroma} | Tables: {}",
                    self.game.tick_count,
                    self.image_tables.len()
                )
            }
        }
    }

    fn render_frame(&mut self) {
        // Sync `INVERTY` (Level 9 potion #4) and colored Lo-Res screen flashes (`DOFLASHON`)
        self.video.inverted = self.view_mode == ViewMode::Play && self.kid.inverted;
        self.video.flash_rgb =
            if self.view_mode == ViewMode::Play && self.music_torches.cue.is_none() {
                if self.guard.merge_flash_ticks > 0 && (self.guard.merge_flash_ticks & 1) == 1 {
                    Some([255, 255, 255])
                } else if self.kid.flash_ticks > 0 && (self.kid.flash_ticks & 1) == 1 {
                    self.kid.flash_rgb
                } else if self.kid.weightless > 0
                    && self.kid.weightless <= 15
                    && (self.game.tick_count & 1) == 1
                {
                    // `wtlessflash` (`TOPCTRL.S:1685-1700`): subtle NTSC warning flash as featherfall expires
                    Some([60, 120, 220])
                } else {
                    None
                }
            } else {
                None
            };

        match self.view_mode {
            ViewMode::TitleScreen => {
                self.video.mode = VideoMode::Dhgr;
                self.title_framebuffer = self
                    .title
                    .render(&mut self.video.dhgr, &self.packed_screens);
                if self.title.screen == TitleScreen::Blackout {
                    self.video.flash_rgb = Some([0, 0, 0]);
                }
            }
            ViewMode::Play => {
                self.video.mode = VideoMode::Hgr;
                if !self.render_current_room(true) {
                    self.render_showcase_scene();
                }
            }
            ViewMode::RoomExplorer => {
                self.video.mode = VideoMode::Hgr;
                if !self.render_current_room(false) {
                    self.render_showcase_scene();
                }
            }
            ViewMode::SpriteShowcase => {
                self.video.mode = VideoMode::Hgr;
                self.render_showcase_scene();
            }
            ViewMode::PrincessCutscene => {
                self.video.mode = VideoMode::Hgr;
                // DOFLASHON switches to lo-res while FrameAdv draws the HGR page.
                if self.cutscene.flash_on {
                    self.video.flash_rgb = Some([255, 255, 255]);
                }
                self.render_princess_cutscene();
            }
        }
    }

    fn advance_title_screen(&mut self) {
        use TitleScreen::*;
        let rem = self.remaining_seconds();
        if self.won {
            let next = match self.title.screen {
                Epilog => VictoryPalace,
                VictoryPalace => Curtain,
                Curtain => Blackout,
                _ => return,
            };
            self.title.start(next, rem, &mut self.audio);
            if next == VictoryPalace {
                self.title.wipe_from = Some(Epilog);
            }
        } else if self.attract_mode {
            match self.title.screen {
                MainBackground => self
                    .title
                    .start(self.title.next_overlay, rem, &mut self.audio),
                Presents => self.title.clean_splash(Author),
                Author => self.title.clean_splash(MainTitle),
                MainTitle => {
                    // CleanScreen restores the hidden splash before DBLEXPAND.
                    self.title.start(Prolog1, rem, &mut self.audio);
                    self.title.wipe_from = Some(MainBackground);
                }
                Prolog1 => {
                    self.view_mode = ViewMode::PrincessCutscene;
                    self.video.mode = VideoMode::Hgr;
                    self.cutscene.start(0, true, rem);
                }
                Prolog2 => self.title.clean_splash(TitleBrief),
                TitleBrief => {
                    self.view_mode = ViewMode::Play;
                    self.video.mode = VideoMode::Hgr;
                    self.select_level(0);
                }
                _ => self.start_attract_mode(),
            }
        } else {
            // Interactive preview retains the supplemental credits card.
            let next = ((self.title.screen as u8) + 1) % 9;
            self.title
                .start(TitleScreen::from_u8(next), rem, &mut self.audio);
        }
    }

    fn render_princess_cutscene(&mut self) {
        let rem_secs = self.remaining_seconds();
        let tick = self.game.tick_count;
        let side_a = self.cutscene.uses_side_a();
        let packed = self.packed_screens.get("PAC.PROOM").map(Vec::as_slice);
        let ch = char_table_refs(&self.image_tables, self.game.level_num, 0, side_a);
        let hgr = self.video.hgr_mut();

        self.cutscene.render(hgr, packed, &ch, rem_secs, tick);

        if self.time_up
            && let Some(bg1) = self.image_tables.get("IMG.BGTAB1.PAL")
        {
            draw_continue_banner(hgr, bg1, true);
        }
    }

    fn render_current_room(&mut self, play_mode: bool) -> bool {
        let is_palace = self.current_is_palace();
        let (bg1_name, bg2_name) = if is_palace {
            ("IMG.BGTAB1.PAL", "IMG.BGTAB2.PAL")
        } else {
            ("IMG.BGTAB1.DUN", "IMG.BGTAB2.DUN")
        };

        let bp_ref = if play_mode {
            self.active_bp
                .as_ref()
                .or_else(|| self.levels.get(&self.game.level_num))
        } else {
            self.levels.get(&self.game.level_num)
        };
        let Some(bp) = bp_ref else {
            return false;
        };
        let (Some(bg1), Some(bg2)) = (
            self.image_tables.get(bg1_name),
            self.image_tables.get(bg2_name),
        ) else {
            return false;
        };

        let room = if play_mode {
            self.kid.room.clamp(1, NUM_ROOMS as u8)
        } else {
            self.game.current_room
        };

        render::room::build_room(
            bp,
            self.game.level_num,
            room,
            is_palace,
            self.game.tick_count,
            (play_mode && self.kid_spawned).then_some(&self.kid),
            &mut self.draw_lists,
        );

        let ch = char_table_refs(
            &self.image_tables,
            self.game.level_num,
            self.guard.char_id,
            true,
        );
        if play_mode && self.kid_spawned {
            self.mover
                .push_mobs_to_draw_lists(bp, room, &mut self.draw_lists);
            self.draw_lists.add_characters(
                bp,
                self.game.level_num,
                room,
                &self.kid,
                &self.guard,
                &ch,
            );
        }

        let hgr = self.video.hgr_mut();
        self.peel.clear();
        self.draw_lists.draw_all(hgr, &mut self.peel, bg1, bg2, &ch);

        if play_mode && self.kid_spawned {
            // `GAMEBG.S:586-595`: hide opponent meter for Mouse (24), Skeleton (4), and non-Lv12 Shadow (1)
            let hide_opp_meter = self.guard.char_id == 24
                || self.guard.char_id == 4
                || (self.guard.char_id == 1 && self.game.level_num != 12);
            let opp_hp = if self.guard.active
                && self.guard.room == room
                && self.guard.alive
                && !hide_opp_meter
            {
                self.guard.hp
            } else {
                0
            };
            draw_strength_meters(
                hgr,
                bg2,
                self.kid.hp,
                self.kid.max_hp,
                opp_hp,
                self.game.tick_count,
                &self.draw_lists,
            );

            // Authentic Apple II HUD message overlays (`GAMEBG.S`)
            // DISPMSG hides the first two frames of ordinary announcements.
            let visible = 1..=timer::BANNER_TICKS - 2;
            if !self.kid.alive {
                if self.death.visible() {
                    let low = (self.kid.block_x & 1) == 0;
                    draw_continue_banner(hgr, bg1, low);
                }
            } else if visible.contains(&self.time_banner_ticks) {
                let remaining_secs = timer::remaining_seconds(self.remaining_ticks);
                let low = remaining_secs <= 60
                    && self.kid.block_y == 1
                    && !matches!(self.kid.action, 3 | 4);
                draw_time_left_banner(hgr, bg1, remaining_secs, low);
            } else if visible.contains(&self.level_banner_ticks)
                && self.game.level_num > 0
                && self.game.level_num < 14
            {
                draw_level_banner(hgr, bg1, self.game.level_num);
            }
        }
        true
    }

    fn render_showcase_scene(&mut self) {
        let hgr = self.video.hgr_mut();
        hgr.clear(0x80);

        if self.showcase.show_backdrop {
            for y in 24..168 {
                let is_mortar = (y % 16) == 0;
                for col in 0..HGR_BYTES_PER_LINE {
                    let brick_edge = ((col + (y / 16) % 2) % 4) == 0;
                    let b = if is_mortar || brick_edge {
                        0x80
                    } else if (col & 1) == 0 {
                        0xAA
                    } else {
                        0xD5
                    };
                    let val = if (y & 1) == 0 { b } else { 0x80 };
                    hgr.write_byte(col, y, val);
                }
            }
            fastblack(hgr, 0, 175, HGR_BYTES_PER_LINE, 7, 0xD5);
            for col in 0..HGR_BYTES_PER_LINE {
                hgr.write_byte(col, 168, 0xFF);
            }
        }

        if let Some(table) = self.image_tables.get(&self.showcase.active_table) {
            if let Some(sp) = table.get(self.showcase.image_id) {
                let xco = self.showcase.pixel_x.div_euclid(7);
                let offset = self.showcase.pixel_x.rem_euclid(7) as u8;
                let mut params = BlitParams::new(xco, self.showcase.yco, offset, self.showcase.op)
                    .mirrored(self.showcase.mirror);
                if params.mirror {
                    params.xco += i16::from(sp.width);
                }
                self.peel.clear();
                self.peel.layrsave(hgr, sp, params);
                lay(hgr, sp, params);
            }
        } else {
            for y in 0..32 {
                for col in 0..HGR_BYTES_PER_LINE {
                    let b = match col / 8 {
                        0 => {
                            if (col & 1) == 0 {
                                0x55
                            } else {
                                0x2A
                            }
                        }
                        1 => {
                            if (col & 1) == 0 {
                                0x2A
                            } else {
                                0x55
                            }
                        }
                        2 => {
                            if (col & 1) == 0 {
                                0xD5
                            } else {
                                0xAA
                            }
                        }
                        3 => {
                            if (col & 1) == 0 {
                                0xAA
                            } else {
                                0xD5
                            }
                        }
                        _ => 0xFF,
                    };
                    hgr.write_byte(col, y, b);
                }
            }
        }
    }
}

fn char_table_refs(
    image_tables: &BTreeMap<String, ImageTable>,
    level_num: u8,
    guard_char_id: u8,
    cutscene_side_a: bool,
) -> [Option<&ImageTable>; 7] {
    let guard_tab = if guard_char_id == 1 {
        "IMG.CHTAB4.SHAD"
    } else {
        level_guard_table_name(level_num)
    };
    let ch6 = if cutscene_side_a {
        image_tables
            .get("IMG.CHTAB6.A")
            .or_else(|| image_tables.get("IMG.CHTAB6.B"))
    } else {
        image_tables
            .get("IMG.CHTAB6.B")
            .or_else(|| image_tables.get("IMG.CHTAB6.A"))
    };
    [
        image_tables.get("IMG.CHTAB1"),
        image_tables.get("IMG.CHTAB2"),
        image_tables.get("IMG.CHTAB3"),
        image_tables
            .get(guard_tab)
            .or_else(|| image_tables.get("IMG.CHTAB4.GD")),
        image_tables.get("IMG.CHTAB5"),
        ch6,
        image_tables.get("IMG.CHTAB7"),
    ]
}

fn fmt_room(room: u8) -> String {
    if room == 0 {
        "-".to_string()
    } else {
        room.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uninterrupted_game_clock_reaches_the_scheduled_timeout_once() {
        let mut engine = Engine::new();
        engine.kid.alive = true;
        engine.level_banner_ticks = timer::BANNER_TICKS;
        let mut notices = Vec::new();
        for frame in 1..=43_505 {
            let previous = engine.next_time_msg;
            engine.keep_time();
            if engine.next_time_msg != previous {
                notices.push(frame);
            }
            assert_eq!(engine.clock_expired(), frame == 43_505);
        }
        assert_eq!(notices.len(), 17);
        assert_eq!(&notices[..2], &[20, 3625]);
        assert_eq!(&notices[14..], &[42_050, 42_776, 43_505]);
        assert_eq!(engine.remaining_ticks, 0);
    }

    #[test]
    fn engine_ticks_and_produces_non_empty_framebuffer() {
        let mut engine = Engine::new();
        engine.set_view_mode(ViewMode::SpriteShowcase);
        assert_eq!(engine.framebuffer().len(), video::FRAMEBUFFER_BYTES);
        engine.set_input(InputState::RIGHT | InputState::ACTION);
        engine.tick();
        assert_eq!(engine.game.tick_count, 1);
        assert_eq!(engine.take_audio_events(), vec![SoundId::SwordClash as u8]);
        assert!(engine.framebuffer().iter().any(|&b| b != 0));
    }

    #[test]
    fn showcase_manual_step_and_animation_both_advance_on_the_same_tick() {
        let mut engine = Engine::new();
        engine.set_view_mode(ViewMode::SpriteShowcase);
        let raw = [
            3, 9, 0x60, 12, 0x60, 15, 0x60, 18, 0x60, // three pointers and end
            1, 1, 0x81, 1, 1, 0x82, 1, 1, 0x84,
        ];
        engine.load_image_table("TEST", &raw).unwrap();
        engine.configure_showcase("TEST", 3, false, HiresOp::Sta, true, false);
        engine.tick();
        assert_eq!(engine.active_image_id(), 3);
        engine.set_input(InputState::ACTION);
        engine.tick();
        assert_eq!(engine.active_image_id(), 2);
        engine.tick();
        assert_eq!(
            engine.active_image_id(),
            2,
            "holding the key does not repeat"
        );
        assert_eq!(engine.take_audio_events(), [SoundId::SwordClash as u8]);
    }

    #[test]
    fn engine_loads_and_blits_image_table() {
        let raw = [
            1u8, // count
            0x05, 0x60, // ptr[0] = $6005
            0x09, 0x60, // end
            2, 1, // w=2, h=1
            0xFF, 0xD5,
        ];
        let mut engine = Engine::new();
        engine.set_view_mode(ViewMode::SpriteShowcase);
        let n = engine.load_image_table("TEST", &raw).expect("load ok");
        assert_eq!(n, 1);
        assert_eq!(engine.active_sprite_count(), 1);
        engine.configure_showcase("TEST", 1, true, HiresOp::Mask, false, true);
        engine.tick();
        assert!(engine.debug_summary().contains("TEST #1/1"));
    }
}
