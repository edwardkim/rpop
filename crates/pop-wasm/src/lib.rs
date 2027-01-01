//! `pop-wasm`: WebAssembly bindings exposing `pop-core` to the browser host.

use pop_core::video::{HiresOp, VideoMode};
use pop_core::{Engine, TilesetOverride, ViewMode};
use wasm_bindgen::prelude::*;

/// Browser-facing handle wrapping the Rust `Engine`.
#[wasm_bindgen]
pub struct PopWasm {
    engine: Engine,
}

#[wasm_bindgen]
impl PopWasm {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        console_error_panic_hook::set_once();
        Self {
            engine: Engine::new(),
        }
    }

    /// Loads an original Apple II `IMG.*` binary sprite table into the engine.
    pub fn load_image_table(&mut self, name: &str, bytes: &[u8]) -> Result<u32, JsValue> {
        self.engine
            .load_image_table(name, bytes)
            .map(|n| n as u32)
            .map_err(|e| JsValue::from_str(&e))
    }

    /// Loads a packed Apple II screen (e.g. `"PAC.PROOM"`).
    pub fn load_packed_screen(&mut self, name: &str, bytes: &[u8]) {
        self.engine.load_packed_screen(name, bytes);
    }

    /// Loads an original Apple II `LEVEL0..14` blueprint and returns its starting room (`1..=24`).
    pub fn load_level(&mut self, level_num: u8, bytes: &[u8]) -> Result<u8, JsValue> {
        self.engine
            .load_level(level_num, bytes)
            .map_err(|e| JsValue::from_str(&e))
    }

    /// Starts a fresh 60-minute game from Level 1.
    pub fn new_game(&mut self) {
        self.engine.new_game();
    }

    /// Starts `LEVEL0` attract-mode auto-demo (`DemoProg1`).
    pub fn start_demo(&mut self) {
        self.engine.start_demo();
    }

    /// Starts the full Apple II attract loop, ending with SilentTitle and the LEVEL0 demo.
    pub fn start_attract_mode(&mut self) {
        self.engine.start_attract_mode();
    }

    /// Displays a specific Title / Prologue / Credits / Epilogue screen (`0..=8`).
    pub fn select_title_screen(&mut self, screen_id: u8) {
        self.engine.select_title_screen(screen_id);
    }

    pub fn view_mode(&self) -> u8 {
        self.engine.view_mode_id()
    }

    pub fn title_screen(&self) -> u8 {
        self.engine.title_screen_id()
    }

    pub fn title_uses_framebuffer(&self) -> bool {
        self.engine.title_uses_framebuffer()
    }

    /// 0 = preview or other mode, 1 = attract, 2 = victory, 3 = final keyboard wait.
    pub fn title_sequence(&self) -> u8 {
        if self.engine.view_mode == ViewMode::PrincessCutscene {
            u8::from(self.engine.attract_mode)
        } else if self.engine.view_mode != ViewMode::TitleScreen {
            0
        } else if self.engine.won {
            if self.engine.title.screen == pop_core::title::TitleScreen::Blackout {
                3
            } else {
                2
            }
        } else {
            u8::from(self.engine.attract_mode)
        }
    }

    pub fn epilogue_playing(&mut self) {
        self.engine.epilogue_playing();
    }

    pub fn title_fade_alpha(&self) -> u8 {
        self.engine.title_fade_alpha()
    }

    pub fn title_wipe_progress(&self) -> u8 {
        self.engine.title_wipe_progress()
    }

    /// Exports compact save string (`Ctrl-G`, allowed on Level >= 3).
    pub fn export_save_state(&mut self) -> Option<String> {
        self.engine.export_save_state()
    }

    /// Restores a saved game string (`Ctrl-L`).
    pub fn import_save_state(&mut self, data: &str) -> bool {
        self.engine.import_save_state(data)
    }

    /// Advances 1 frame while paused (`ESC` single-step).
    pub fn step_frame(&mut self) {
        self.engine.step_frame();
    }

    /// Switches to Princess Cutscene mode and plays cutscene `cut_id` (`0..=8`).
    pub fn select_cutscene(&mut self, cut_id: u8) {
        self.engine.select_cutscene(cut_id);
    }

    pub fn current_cutscene(&self) -> u8 {
        self.engine.current_cutscene()
    }

    pub fn cutscene_frame_ms(&self) -> f64 {
        self.engine.cutscene.frame_ms()
    }

    pub fn finish_cutscene_flash(&mut self) -> bool {
        self.engine.finish_cutscene_flash()
    }

    pub fn set_cutscene_playing(&mut self, playing: bool) {
        if self.engine.view_mode == ViewMode::PrincessCutscene {
            self.engine.cutscene.set_playing(playing);
        }
    }

    /// Switches active level and spawns Kid at its starting room.
    pub fn select_level(&mut self, level_num: u8) -> u8 {
        self.engine.select_level(level_num)
    }

    /// Respawns Kid at the current level's starting location.
    pub fn respawn_kid(&mut self) {
        self.engine.respawn_kid();
    }

    /// Shows the Apple II `"XX MINUTES LEFT"` HUD overlay.
    pub fn show_time_banner(&mut self) {
        self.engine.show_time_banner();
    }

    /// Toggles pause state during Play mode.
    pub fn toggle_pause(&mut self) -> bool {
        self.engine.toggle_pause()
    }

    /// True while the game or the automatic intro is paused.
    pub fn paused(&self) -> bool {
        (self.engine.view_mode == ViewMode::Play || self.title_sequence() == 1)
            && self.engine.paused
    }

    /// Switches active room (`1..=24`) in the current level.
    pub fn select_room(&mut self, room: u8) {
        self.engine.select_room(room);
    }

    /// Steps into an adjacent room (`0`=Left, `1`=Right, `2`=Up, `3`=Down).
    pub fn step_room(&mut self, dir: u8) -> u8 {
        self.engine.step_room(dir)
    }

    /// Switches view mode: `0`=Play, `1`=RoomExplorer, `2`=SpriteShowcase, `3`=PrincessCutscene, `4`=TitleScreen.
    pub fn set_view_mode(&mut self, mode: u8) {
        self.engine.set_view_mode(ViewMode::from_u8(mode));
    }

    /// Sets tileset override: `0` = Auto (by level), `1` = Dungeon, `2` = Palace.
    pub fn set_tileset_override(&mut self, ov: u8) {
        self.engine
            .set_tileset_override(TilesetOverride::from_u8(ov));
    }

    pub fn current_level(&self) -> u8 {
        self.engine.current_level()
    }

    pub fn current_room(&self) -> u8 {
        self.engine.current_room()
    }

    pub fn remaining_seconds(&self) -> u32 {
        self.engine.remaining_seconds()
    }

    /// Configures the Phase 1 interactive `HIRES.S` sprite blitter viewer.
    pub fn configure_showcase(
        &mut self,
        table_name: &str,
        image_id: u8,
        mirror: bool,
        op: u8,
        animate: bool,
        show_backdrop: bool,
    ) {
        self.engine.configure_showcase(
            table_name,
            image_id,
            mirror,
            HiresOp::from_u8(op),
            animate,
            show_backdrop,
        );
    }

    pub fn active_sprite_count(&self) -> u32 {
        self.engine.active_sprite_count() as u32
    }

    pub fn active_image_id(&self) -> u8 {
        self.engine.active_image_id()
    }

    /// Updates player input bitmask (`InputState` flags).
    pub fn set_input(&mut self, mask: u16) {
        self.engine.set_input(mask);
    }

    /// SETCENTER uses raw paddle counts. A count with bit 7 set means no device.
    pub fn center_joystick(&mut self, x: u8, y: u8) -> bool {
        self.engine.joystick.calibrate(x, y)
    }

    pub fn select_keyboard(&mut self) {
        self.engine.joystick.select_keyboard();
    }

    pub fn set_joystick_axes(&mut self, x: u8, y: u8) {
        self.engine.joystick.set_axes(x, y);
    }

    pub fn flip_joystick_x(&mut self) -> bool {
        self.engine.joystick.flip_x()
    }

    pub fn flip_joystick_y(&mut self) -> bool {
        self.engine.joystick.flip_y()
    }

    pub fn port_version(&self) -> String {
        env!("CARGO_PKG_VERSION").into()
    }

    /// Switches Apple II video mode: `0` = HGR (280x192), `1` = DHGR (560x192 / 140x192).
    pub fn set_video_mode(&mut self, mode: u8) {
        self.engine.set_video_mode(VideoMode::from_u8(mode));
    }

    /// Toggles NTSC color decoding vs. Apple II green monochrome monitor.
    pub fn set_color_mode(&mut self, color: bool) {
        self.engine.set_color_mode(color);
    }

    /// Advances simulation by one game tick and updates the RGBA framebuffer.
    pub fn tick(&mut self) {
        self.engine.tick();
    }

    /// Zero means no cue is holding the game between frames.
    pub fn music_wait_cue(&self) -> u8 {
        self.engine.music_wait_cue().map_or(0, |id| id as u8)
    }

    pub fn continue_visible(&self) -> bool {
        self.engine.continue_visible()
    }

    /// Refresh a single torch while a gameplay recording is playing.
    pub fn tick_music(&mut self) {
        self.engine.tick_music();
    }

    pub fn width(&self) -> u32 {
        self.engine.screen_width() as u32
    }

    pub fn height(&self) -> u32 {
        self.engine.screen_height() as u32
    }

    /// Pointer to the internal RGBA8888 framebuffer in WASM linear memory.
    pub fn framebuffer_ptr(&self) -> *const u8 {
        self.engine.framebuffer().as_ptr()
    }

    /// Byte length of the RGBA8888 framebuffer (`560 * 192 * 4`).
    pub fn framebuffer_len(&self) -> usize {
        self.engine.framebuffer().len()
    }

    /// Drains queued sound effect IDs (`SoundId`) emitted since the last call.
    pub fn take_audio_events(&mut self) -> Vec<u8> {
        self.engine.take_audio_events()
    }

    /// Returns a one-line status string for the HUD/debug overlay.
    pub fn debug_info(&self) -> String {
        self.engine.debug_summary()
    }
}

impl Default for PopWasm {
    fn default() -> Self {
        Self::new()
    }
}
