//! Apple IIe/IIc title and victory screens (MASTER.S:664–919). Decode the
//! packed pages when supplied. Other hosts can use the preview art or atlas.

use crate::audio::{AudioQueue, SoundId};
use crate::video::unpack::{try_dbl_expand, try_delta_expand};
use crate::video::{DHGR_BYTES_PER_LINE, DHGR_COLOR_WIDTH, DhgrPage, SCREEN_HEIGHT};
use std::collections::BTreeMap;

// Host approximation for a visible WipeRgtExp across the 80 columns.
const WIPE_TICKS: u16 = 6;

// Estimates for the two distinct 6502 busy loops at the host's 12 Hz.
// tpause polls StartGame? (no input), pauseNI only counts down.
const fn delay(units: u32, cycles: u32) -> u16 {
    ((units * cycles * 12 + 511_500) / 1_023_000) as u16
}

const fn tpause(units: u32) -> u16 {
    delay(units, 32_284)
}

const fn pause_ni(units: u32) -> u16 {
    delay(units, 25_736)
}

/// Individual title/prologue/credits/epilogue cards in the Prince of Persia attract & victory flow.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum TitleScreen {
    /// Palace background, restored between the publisher, author and title.
    #[default]
    MainBackground = 0,
    /// `main_background` + `"Brøderbund Software presents"` overlay.
    Presents = 1,
    /// `main_background` + `"a game by Jordan Mechner"` overlay.
    Author = 2,
    /// Full `"PRINCE OF PERSIA"` title logo over the archway (`prince`).
    MainTitle = 3,
    /// Prologue 1: `"In the Sultan's absence..."` (`in_the_absence` + `02-prologue-b`).
    Prolog1 = 4,
    /// Prologue 2 (after Cut 0): `"Marry Jaffar... or die within the hour..."` (`marry_jaffar`).
    Prolog2 = 5,
    /// Silent title reprise immediately before the demo.
    TitleBrief = 6,
    /// Supplemental credits available in manual preview only.
    Credits = 7,
    /// Victory Epilogue (after Cut 7): `"The tyrant Jaffar lies dead..."` (`the_tyrant` + `22-epilogue`).
    Epilog = 8,
    VictoryPalace = 9,
    Curtain = 10,
    Blackout = 11,
}

impl TitleScreen {
    pub const fn from_u8(v: u8) -> Self {
        match v {
            0 => Self::MainBackground,
            1 => Self::Presents,
            2 => Self::Author,
            3 => Self::MainTitle,
            4 => Self::Prolog1,
            5 => Self::Prolog2,
            6 => Self::TitleBrief,
            7 => Self::Credits,
            9 => Self::VictoryPalace,
            10 => Self::Curtain,
            11 => Self::Blackout,
            _ => Self::Epilog,
        }
    }

    /// MASTER.S PlaySongI supplies a tpause count when music is disabled.
    pub const fn duration(self) -> u16 {
        match self {
            Self::MainBackground => tpause(44),
            Self::Presents | Self::Author => tpause(80),
            Self::MainTitle => tpause(140),
            Self::Prolog1 | Self::Prolog2 => tpause(250),
            Self::TitleBrief => tpause(160),
            Self::Credits => 72,
            // Retain a reading interval for hosts with no epilogue playback.
            Self::Epilog => 156 + pause_ni(15),
            Self::VictoryPalace => pause_ni(75),
            Self::Curtain => pause_ni(60),
            Self::Blackout => 0, // waits for a keyboard strobe
        }
    }

    /// Human-readable status line title.
    pub const fn label(self) -> &'static str {
        match self {
            Self::MainBackground => "Intro — Palace of Persia",
            Self::Presents => "Intro — Broderbund Software Presents",
            Self::Author => "Intro — A Game by Jordan Mechner",
            Self::MainTitle => "PRINCE OF PERSIA — Press Shift / Enter / Click to Play",
            Self::Prolog1 => "Prologue — In the Sultan's Absence...",
            Self::Prolog2 => "Prologue — Marry Jaffar... or Die Within the Hour",
            Self::TitleBrief => "PRINCE OF PERSIA",
            Self::Credits => "Credits — Prince of Persia (1989)",
            Self::Epilog => "VICTORY EPILOGUE — The Tyrant Jaffar Lies Dead!",
            Self::VictoryPalace => "Victory — Palace of Persia",
            Self::Curtain => "Victory — Curtain",
            Self::Blackout => "Victory — Press a key to return to the intro",
        }
    }

    /// Music cue emitted when entering this screen (if any).
    pub const fn entry_music(self) -> Option<SoundId> {
        match self {
            Self::MainBackground => Some(SoundId::PrologueAMusic),
            Self::Prolog1 => Some(SoundId::PrologueBMusic),
            Self::Prolog2 => Some(SoundId::TimerMusic),
            Self::Epilog => Some(SoundId::EpilogueMusic),
            Self::Curtain => Some(SoundId::CurtainMusic),
            _ => None,
        }
    }
}

/// Active title/prologue/epilogue presentation state.
#[derive(Debug, Clone)]
pub struct TitleState {
    pub screen: TitleScreen,
    pub frame: u16,
    pub duration: u16,
    pub remaining_seconds: u32,
    pub finished: bool,
    pub(crate) next_overlay: TitleScreen,
    pub(crate) wipe_from: Option<TitleScreen>,
}

impl Default for TitleState {
    fn default() -> Self {
        Self {
            screen: TitleScreen::MainBackground,
            frame: 0,
            duration: TitleScreen::MainBackground.duration(),
            remaining_seconds: 3600,
            finished: false,
            next_overlay: TitleScreen::Presents,
            wipe_from: None,
        }
    }
}

impl TitleState {
    pub fn start(&mut self, screen: TitleScreen, remaining_seconds: u32, audio: &mut AudioQueue) {
        self.screen = screen;
        self.frame = 0;
        self.duration = screen.duration();
        self.remaining_seconds = remaining_seconds;
        self.finished = false;
        self.next_overlay = TitleScreen::Presents;
        self.wipe_from = None;
        if let Some(snd) = screen.entry_music() {
            audio.push(snd);
        }
    }

    /// CleanScreen restores the saved, unlettered splash. SilentTitle
    /// expands that same page over the second half of the prologue.
    pub(crate) fn clean_splash(&mut self, next: TitleScreen) {
        self.screen = TitleScreen::MainBackground;
        self.frame = 0;
        self.finished = false;
        self.next_overlay = next;
        self.wipe_from = (next == TitleScreen::TitleBrief).then_some(TitleScreen::Prolog2);
        self.duration = match next {
            TitleScreen::Author => tpause(42),
            TitleScreen::MainTitle => tpause(38),
            TitleScreen::TitleBrief => tpause(20),
            _ => unreachable!("invalid splash overlay"),
        };
    }

    pub(crate) fn epilogue_playing(&mut self) {
        // The browser holds this card for actual playback before these ticks.
        self.duration = pause_ni(15);
    }

    pub fn tick(&mut self) {
        if self.finished || self.screen == TitleScreen::Blackout {
            return;
        }
        self.frame = self.frame.saturating_add(1);
        if self.frame >= self.duration {
            self.finished = true;
        }
    }

    // The IIe/IIc switches pages directly. Only the IIGS uses fades.
    pub const fn fade_alpha(&self) -> u8 {
        if matches!(self.screen, TitleScreen::Blackout) {
            0
        } else {
            255
        }
    }

    /// DBLEXPAND draws from the left. DELTAEXPPOP switches pages atomically.
    pub fn wipe_progress(&self) -> u8 {
        if self.wipe_from.is_some() && self.frame < WIPE_TICKS {
            ((u32::from(self.frame) * 255) / u32::from(WIPE_TICKS)) as u8
        } else {
            255
        }
    }

    pub(crate) fn render(&self, page: &mut DhgrPage, screens: &BTreeMap<String, Vec<u8>>) -> bool {
        let packed = self.screen.draw_page(page, screens);
        if let Some(previous) = self.wipe_from.filter(|_| self.wipe_progress() < 255) {
            let mut old = DhgrPage::new();
            previous.draw_page(&mut old, screens);
            let columns = usize::from(self.frame) * DHGR_BYTES_PER_LINE / usize::from(WIPE_TICKS);
            for column in columns..DHGR_BYTES_PER_LINE {
                for y in 0..SCREEN_HEIGHT {
                    page.write_byte(column, y, old.read_byte(column, y));
                }
            }
        }
        packed
    }

    pub fn render_dhgr(&self, page: &mut DhgrPage, tick_count: u64) {
        self.screen.draw_fallback(page, tick_count);
    }
}

impl TitleScreen {
    fn draw_page(self, page: &mut DhgrPage, screens: &BTreeMap<String, Vec<u8>>) -> bool {
        if self == Self::Blackout {
            page.clear(0);
            return true;
        }
        if self.unpack(page, screens).is_some() {
            return true;
        }
        // Missing or invalid data affects only this card. Keep static pages
        // identical across CleanScreen and the final curtain.
        self.draw_fallback(page, 0);
        false
    }

    fn unpack(self, page: &mut DhgrPage, screens: &BTreeMap<String, Vec<u8>>) -> Option<()> {
        let background = match self {
            Self::Prolog1 => "PAC.PROLOG",
            Self::Prolog2 => "PAC.SUMUP",
            Self::Epilog => "PAC.EPILOG",
            Self::Credits | Self::Blackout => return None,
            _ => "PAC.SPLASH",
        };
        // Each overlay starts from a clean page, even during direct preview.
        try_dbl_expand(screens.get(background)?, page)?;
        let delta = match self {
            Self::Presents => "DEL.PRESENTS",
            Self::Author => "DEL.BYLINE",
            Self::MainTitle | Self::TitleBrief => "DEL.TITLE",
            _ => return Some(()),
        };
        try_delta_expand(screens.get(delta)?, page)?;
        Some(())
    }

    fn draw_fallback(self, page: &mut DhgrPage, tick_count: u64) {
        page.clear(0);
        match self {
            Self::Prolog1 | Self::Prolog2 | Self::Credits => {
                draw_scroll_frame_dhgr(page, 0x2, 0x1, 0xD, 0x9);
                draw_dhgr_text_lines(page, self);
            }
            Self::Epilog => {
                draw_scroll_frame_dhgr(page, 0x1, 0x8, 0xD, 0x9);
                draw_dhgr_text_lines(page, self);
            }
            Self::Blackout => {}
            _ => draw_palace_arch_dhgr(page, tick_count, self),
        }
    }
}

/// Draws a 16-color Apple II DHGR Persian archway & palace skyline (`140x192`).
fn draw_palace_arch_dhgr(page: &mut DhgrPage, tick_count: u64, screen: TitleScreen) {
    // Ornate outer carpet border
    draw_scroll_frame_dhgr(page, 0x2, 0x1, 0xD, 0x9);

    // Night sky gradient inside arch
    for y in 18..148 {
        for cx in 14..(DHGR_COLOR_WIDTH - 14) {
            let color = if y < 52 {
                0x0
            } else if y < 88 {
                if ((cx + y) & 1) == 0 { 0x2 } else { 0x0 }
            } else if y < 118 {
                0x2
            } else {
                0x3
            };
            page.set_color_pixel(cx, y, color);
        }
    }

    // Golden crescent moon
    for dy in -7i32..=7 {
        for dx in -5i32..=5 {
            if dx * dx * 2 + dy * dy <= 42 && (dx - 2) * (dx - 2) * 2 + (dy + 1) * (dy + 1) > 30 {
                let x = (104 + dx) as usize;
                let y = (36 + dy) as usize;
                page.set_color_pixel(x, y, 0xD);
            }
        }
    }

    // Twinkling stars
    const STARS: [(usize, usize); 10] = [
        (28, 28),
        (46, 24),
        (64, 34),
        (82, 26),
        (114, 48),
        (36, 48),
        (56, 56),
        (90, 44),
        (74, 22),
        (42, 38),
    ];
    for (i, &(sx, sy)) in STARS.iter().enumerate() {
        let twinkle = ((tick_count as usize) + i * 5) % 9;
        let c = if twinkle < 2 { 0xF } else { 0xD };
        page.set_color_pixel(sx, sy, c);
    }

    // Distant Persian palace dome & twin minarets
    fill_rect_dhgr(page, 48, 92, 44, 30, 0x9);
    fill_rect_dhgr(page, 50, 94, 40, 26, 0xD);
    // Central onion dome
    for dy in 0..16usize {
        let half = match dy {
            0..=2 => 1,
            3..=5 => 4,
            6..=10 => 9,
            _ => 11,
        };
        let y = 76 + dy;
        for cx in (70 - half)..=(70 + half) {
            page.set_color_pixel(cx, y, if cx < 70 { 0xD } else { 0x9 });
        }
    }
    // Minarets
    fill_rect_dhgr(page, 40, 82, 5, 40, 0x9);
    fill_rect_dhgr(page, 95, 82, 5, 40, 0x9);
    // Glowing arched windows
    for wx in [56usize, 68, 80] {
        fill_rect_dhgr(page, wx, 102, 4, 9, 0x1);
        fill_rect_dhgr(page, wx + 1, 104, 2, 6, 0xF);
    }

    // Foreground rocky cliffs
    fill_rect_dhgr(page, 14, 120, 112, 46, 0x8);
    for cx in 14..126 {
        let ridge = 114 + ((cx * 7 + (cx / 5) * 3) % 10);
        for y in ridge..126 {
            page.set_color_pixel(cx, y, if (cx & 1) == 0 { 0x3 } else { 0x8 });
        }
    }

    // Golden pointed arch silhouette framing top corners
    for y in 18..64usize {
        let span = ((64 - y) * 32) / 46;
        for dx in 0..span {
            page.set_color_pixel(14 + dx, y, if dx + 2 >= span { 0xD } else { 0x2 });
            page.set_color_pixel(125 - dx, y, if dx + 2 >= span { 0xD } else { 0x2 });
        }
    }

    // Overlay center placard depending on screen
    match screen {
        TitleScreen::MainTitle | TitleScreen::TitleBrief => {
            fill_rect_dhgr(page, 18, 122, 104, 34, 0x0);
            draw_box_border_dhgr(page, 18, 122, 104, 34, 0xD);
            draw_dhgr_str(page, 26, 128, "PRINCE OF PERSIA", 0xF);
            draw_dhgr_str(page, 30, 142, "JORDAN MECHNER", 0xD);
        }
        TitleScreen::Presents => {
            fill_rect_dhgr(page, 26, 86, 88, 30, 0x0);
            draw_box_border_dhgr(page, 26, 86, 88, 30, 0xD);
            draw_dhgr_str(page, 40, 92, "BRODERBUND", 0xF);
            draw_dhgr_str(page, 46, 104, "PRESENTS", 0xD);
        }
        TitleScreen::Author => {
            fill_rect_dhgr(page, 28, 88, 84, 28, 0x0);
            draw_box_border_dhgr(page, 28, 88, 84, 28, 0xD);
            draw_dhgr_str(page, 44, 94, "A GAME BY", 0x7);
            draw_dhgr_str(page, 32, 104, "JORDAN MECHNER", 0xF);
        }
        _ => {}
    }
}

fn draw_scroll_frame_dhgr(page: &mut DhgrPage, bg: u8, border_fill: u8, gold: u8, accent: u8) {
    // Interior fill
    fill_rect_dhgr(page, 0, 0, DHGR_COLOR_WIDTH, SCREEN_HEIGHT, bg);
    // Outer crimson/gold frame
    fill_rect_dhgr(page, 0, 0, DHGR_COLOR_WIDTH, 14, border_fill);
    fill_rect_dhgr(
        page,
        0,
        SCREEN_HEIGHT - 16,
        DHGR_COLOR_WIDTH,
        16,
        border_fill,
    );
    fill_rect_dhgr(page, 0, 0, 10, SCREEN_HEIGHT, border_fill);
    fill_rect_dhgr(
        page,
        DHGR_COLOR_WIDTH - 10,
        0,
        10,
        SCREEN_HEIGHT,
        border_fill,
    );

    // Repeating diamond border motifs
    for x in (4..DHGR_COLOR_WIDTH - 4).step_by(8) {
        page.set_color_pixel(x, 6, gold);
        page.set_color_pixel(x + 1, 5, accent);
        page.set_color_pixel(x + 1, 7, accent);
        page.set_color_pixel(x, SCREEN_HEIGHT - 8, gold);
    }
    draw_box_border_dhgr(
        page,
        10,
        14,
        DHGR_COLOR_WIDTH - 20,
        SCREEN_HEIGHT - 30,
        gold,
    );
    draw_box_border_dhgr(
        page,
        12,
        16,
        DHGR_COLOR_WIDTH - 24,
        SCREEN_HEIGHT - 34,
        accent,
    );
}

fn draw_dhgr_text_lines(page: &mut DhgrPage, screen: TitleScreen) {
    let lines: &[&str] = match screen {
        TitleScreen::Prolog1 => &[
            "IN THE SULTAN'S ABSENCE",
            "THE GRAND VIZIER JAFFAR",
            "RULES WITH THE IRON FIST",
            "OF TYRANNY. ONLY ONE",
            "OBSTACLE REMAINS:",
            "THE SULTAN'S DAUGHTER...",
        ],
        TitleScreen::Prolog2 => &[
            "MARRY JAFFAR... OR DIE",
            "WITHIN THE HOUR. ALL THE",
            "PRINCESS'S HOPES REST ON",
            "THE BRAVE YOUTH SHE LOVES.",
            "HE IS ALREADY A PRISONER",
            "IN JAFFAR'S DUNGEONS...",
        ],
        TitleScreen::Credits => &[
            "PRINCE OF PERSIA (1989)",
            "",
            "CREATED BY JORDAN MECHNER",
            "MUSIC BY FRANCIS MECHNER",
            "APPLE II RUST / WASM PORT",
        ],
        TitleScreen::Epilog => &[
            "THE TYRANT JAFFAR IS DEAD!",
            "THE PEOPLE OF PERSIA HAIL",
            "THEIR PRINCESS AND THE",
            "BRAVE YOUTH WHO SAVED HER.",
            "HE SHALL BE KNOWN FOREVER",
            "AS... PRINCE OF PERSIA!",
        ],
        _ => &[],
    };

    for (idx, line) in lines.iter().enumerate() {
        let y = 34 + idx * 18;
        let color = if idx == 0 { 0xD } else { 0xF };
        draw_dhgr_str(page, 18, y, line, color);
    }
}

fn fill_rect_dhgr(page: &mut DhgrPage, x0: usize, y0: usize, w: usize, h: usize, color: u8) {
    let x1 = (x0 + w).min(DHGR_COLOR_WIDTH);
    let y1 = (y0 + h).min(SCREEN_HEIGHT);
    for y in y0..y1 {
        for x in x0..x1 {
            page.set_color_pixel(x, y, color);
        }
    }
}

fn draw_box_border_dhgr(page: &mut DhgrPage, x0: usize, y0: usize, w: usize, h: usize, color: u8) {
    if w == 0 || h == 0 {
        return;
    }
    let x1 = (x0 + w - 1).min(DHGR_COLOR_WIDTH - 1);
    let y1 = (y0 + h - 1).min(SCREEN_HEIGHT - 1);
    for x in x0..=x1 {
        page.set_color_pixel(x, y0, color);
        page.set_color_pixel(x, y1, color);
    }
    for y in y0..=y1 {
        page.set_color_pixel(x0, y, color);
        page.set_color_pixel(x1, y, color);
    }
}

/// Compact 3x5 bitmap font renderer for DHGR `140x192` fallback text (4 color-px per glyph).
fn draw_dhgr_str(page: &mut DhgrPage, start_x: usize, start_y: usize, text: &str, color: u8) {
    let mut x = start_x;
    for ch in text.bytes() {
        let bits = glyph_3x5(ch.to_ascii_uppercase());
        for row in 0..5usize {
            let row_bits = (bits >> ((4 - row) * 3)) & 0x7;
            for col in 0..3usize {
                if ((row_bits >> (2 - col)) & 1) != 0 {
                    let py = start_y + row * 2;
                    page.set_color_pixel(x + col, py, color);
                    page.set_color_pixel(x + col, py + 1, color);
                }
            }
        }
        x += 4;
        if x + 4 >= DHGR_COLOR_WIDTH - 12 {
            break;
        }
    }
}

const fn glyph_3x5(ch: u8) -> u16 {
    match ch {
        b'A' => 0b010_101_111_101_101,
        b'B' => 0b110_101_110_101_110,
        b'C' => 0b011_100_100_100_011,
        b'D' => 0b110_101_101_101_110,
        b'E' => 0b111_100_110_100_111,
        b'F' => 0b111_100_110_100_100,
        b'G' => 0b011_100_101_101_011,
        b'H' => 0b101_101_111_101_101,
        b'I' => 0b111_010_010_010_111,
        b'J' => 0b001_001_001_101_010,
        b'K' => 0b101_101_110_101_101,
        b'L' => 0b100_100_100_100_111,
        b'M' => 0b101_111_101_101_101,
        b'N' => 0b110_101_101_101_101,
        b'O' => 0b010_101_101_101_010,
        b'P' => 0b110_101_110_100_100,
        b'Q' => 0b010_101_101_111_011,
        b'R' => 0b110_101_110_101_101,
        b'S' => 0b011_100_010_001_110,
        b'T' => 0b111_010_010_010_010,
        b'U' => 0b101_101_101_101_111,
        b'V' => 0b101_101_101_101_010,
        b'W' => 0b101_101_101_111_101,
        b'X' => 0b101_101_010_101_101,
        b'Y' => 0b101_101_010_010_010,
        b'Z' => 0b111_001_010_100_111,
        b'0' => 0b111_101_101_101_111,
        b'1' => 0b010_110_010_010_111,
        b'2' => 0b110_001_010_100_111,
        b'3' => 0b110_001_010_001_110,
        b'4' => 0b101_101_111_001_001,
        b'5' => 0b111_100_110_001_110,
        b'6' => 0b011_100_111_101_111,
        b'7' => 0b111_001_010_010_010,
        b'8' => 0b111_101_111_101_111,
        b'9' => 0b111_101_111_001_110,
        b'.' => 0b000_000_000_000_010,
        b':' => 0b000_010_000_010_000,
        b'!' => 0b010_010_010_000_010,
        b'\'' => 0b010_010_000_000_000,
        b'(' => 0b010_100_100_100_010,
        b')' => 0b010_001_001_001_010,
        b'/' => 0b001_001_010_100_100,
        b'-' => 0b000_000_111_000_000,
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::video::SCREEN_WIDTH;

    #[test]
    fn all_title_screens_render_dhgr_and_finish() {
        let mut page = DhgrPage::new();
        let mut rgba = vec![0u8; SCREEN_WIDTH * SCREEN_HEIGHT * 4];
        for id in 0..=8u8 {
            let screen = TitleScreen::from_u8(id);
            let mut st = TitleState::default();
            let mut audio = AudioQueue::new();
            st.start(screen, 1800, &mut audio);
            st.render_dhgr(&mut page, 12);
            page.render_rgba(&mut rgba, true);
            assert!(
                rgba.chunks_exact(4)
                    .any(|px| px[0] > 0 || px[1] > 0 || px[2] > 0),
                "screen {screen:?} rendered completely black"
            );
            for _ in 0..screen.duration() {
                st.tick();
            }
            assert!(
                st.finished,
                "screen {screen:?} did not finish after duration"
            );
        }
    }
}
