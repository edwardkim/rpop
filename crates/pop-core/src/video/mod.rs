//! Apple II Video Subsystem supporting both HGR (gameplay) and DHGR (title/cutscenes).

pub mod dhgr;
pub mod hgr;
pub mod hires;
pub mod palette;
pub mod sprite;
pub mod tables;
pub mod unpack;

pub use dhgr::{DHGR_BYTES_PER_LINE, DHGR_COLOR_WIDTH, DhgrPage};
pub use hgr::{HGR_BYTES_PER_LINE, HGR_LOGICAL_WIDTH, HGR_PAGE_SIZE, HgrPage, HiresOp};
pub use hires::{BlitParams, ClipRect, PeelBuffer, PeelEntry, fastblack, fastlay, fastmask, lay};
pub use sprite::{ImageTable, Sprite};
pub use unpack::{dbl_expand, delta_expand, sng_expand};

/// Native output framebuffer width in pixels (560 Apple II half-dots).
pub const SCREEN_WIDTH: usize = 560;
/// Native Apple II scanline height.
pub const SCREEN_HEIGHT: usize = 192;
/// Byte length of the RGBA8888 output framebuffer.
pub const FRAMEBUFFER_BYTES: usize = SCREEN_WIDTH * SCREEN_HEIGHT * 4;

/// HGR and DHGR expand to the same 560 dots per monochrome scanline.
fn write_mono_line(row: &mut [u8], dots: &[u8; SCREEN_WIDTH]) {
    for (pixel, &dot) in row.chunks_exact_mut(4).zip(dots) {
        let color = if dot == 0 {
            palette::MONO_OFF
        } else {
            palette::MONO_ON
        };
        pixel.copy_from_slice(&color);
    }
}

/// Active Apple II graphics mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum VideoMode {
    /// Single Hi-Res (280x192, 6 artifact colors) — used during Prince of Persia gameplay.
    Hgr = 0,
    /// Double Hi-Res (560x192 mono / 140x192 16-color) — used for title/prologue/epilogue.
    Dhgr = 1,
}

impl VideoMode {
    pub const fn from_u8(v: u8) -> Self {
        match v {
            1 => Self::Dhgr,
            _ => Self::Hgr,
        }
    }
}

/// Complete Apple II dual-page video state and RGBA presentation buffer.
pub struct Video {
    pub mode: VideoMode,
    pub color_mode: bool,
    /// `INVERTY` upside-down screen toggle (`HIRES.S:2098`, Level 9 potion #4).
    pub inverted: bool,
    /// Optional Lo-Res color flash override (`TOPCTRL.S:990` `DOFLASHON`): RGB triple.
    pub flash_rgb: Option<[u8; 3]>,
    pub active_page: usize,
    pub hgr_pages: [HgrPage; 2],
    pub dhgr: DhgrPage,
    rgba: Vec<u8>,
}

impl Default for Video {
    fn default() -> Self {
        Self::new()
    }
}

impl Video {
    pub fn new() -> Self {
        Self {
            mode: VideoMode::Hgr,
            color_mode: true,
            inverted: false,
            flash_rgb: None,
            active_page: 0,
            hgr_pages: [HgrPage::new(), HgrPage::new()],
            dhgr: DhgrPage::new(),
            rgba: vec![0; FRAMEBUFFER_BYTES],
        }
    }

    pub fn hgr_mut(&mut self) -> &mut HgrPage {
        &mut self.hgr_pages[self.active_page & 1]
    }

    pub fn flip_page(&mut self) {
        self.active_page ^= 1;
    }

    /// Decodes the currently active Apple II video memory into the RGBA8888 buffer.
    pub fn present(&mut self) {
        if let Some([r, g, b]) = self.flash_rgb {
            for px in self.rgba.chunks_exact_mut(4) {
                px[0] = r;
                px[1] = g;
                px[2] = b;
                px[3] = 255;
            }
            return;
        }
        match self.mode {
            VideoMode::Hgr => {
                self.hgr_pages[self.active_page & 1].render_rgba_ex(
                    &mut self.rgba,
                    self.color_mode,
                    self.inverted,
                );
            }
            VideoMode::Dhgr => {
                self.dhgr.render_rgba(&mut self.rgba, self.color_mode);
            }
        }
    }

    pub fn rgba(&self) -> &[u8] {
        &self.rgba
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use palette::{MONO_OFF, MONO_ON};

    #[test]
    fn monochrome_dots_cross_byte_boundaries_and_stop_at_the_screen_edge() {
        let mut video = Video::new();
        video.color_mode = false;
        // HGR bit 7 shifts the last pixel of each byte one half-dot to the right.
        video.hgr_mut().write_byte(0, 0, 0xc0);
        video.hgr_mut().write_byte(39, 0, 0xc0);
        video.dhgr.write_byte(1, 0, 0x40);
        video.dhgr.write_byte(2, 0, 0x01);
        video.dhgr.write_byte(79, 0, 0x40);
        for mode in [VideoMode::Hgr, VideoMode::Dhgr] {
            video.mode = mode;
            video.present();
            let pixels = video.rgba().chunks_exact(4);
            for (i, pixel) in pixels.take(SCREEN_WIDTH + 1).enumerate() {
                let expected = if matches!(i, 13 | 14 | 559) {
                    MONO_ON
                } else {
                    MONO_OFF
                };
                assert_eq!(pixel, expected, "{mode:?} at dot {i}");
            }
        }
    }
}
