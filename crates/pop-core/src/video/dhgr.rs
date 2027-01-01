//! Apple II Double Hi-Res (DHGR) graphics buffer and 16-color decoder.
//!
//! Title, prologue, and epilogue screens in Prince of Persia (`MASTER.S`,
//! `UNPACK.S`) use Apple IIe/IIc Double Hi-Res graphics:
//! - 16KB total video memory: 8KB Aux RAM + 8KB Main RAM interleaved per byte
//! - 80 bytes per scanline × 7 bits = 560 monochrome dots
//! - 140×192 16-color NTSC mode (4 consecutive dots form 1 color pixel).

use super::hgr::{HGR_BYTES_PER_LINE, HGR_PAGE_SIZE, hgr_line_offset};
use super::palette::DHGR_PALETTE;
use super::{SCREEN_HEIGHT, SCREEN_WIDTH, write_mono_line};

pub const DHGR_BYTES_PER_LINE: usize = HGR_BYTES_PER_LINE * 2; // 80 bytes
pub const DHGR_COLOR_WIDTH: usize = SCREEN_WIDTH / 4; // 140 4-bit color pixels

/// A 16KB Apple II Double Hi-Res page (Aux RAM + Main RAM).
#[derive(Clone)]
pub struct DhgrPage {
    pub aux: [u8; HGR_PAGE_SIZE],
    pub main: [u8; HGR_PAGE_SIZE],
}

impl Default for DhgrPage {
    fn default() -> Self {
        Self::new()
    }
}

impl DhgrPage {
    pub const fn new() -> Self {
        Self {
            aux: [0; HGR_PAGE_SIZE],
            main: [0; HGR_PAGE_SIZE],
        }
    }

    pub fn clear(&mut self, fill: u8) {
        self.aux.fill(fill);
        self.main.fill(fill);
    }

    /// Writes a byte at display column `0..80` (even columns -> Aux, odd -> Main).
    #[inline]
    pub fn write_byte(&mut self, col80: usize, y: usize, val: u8) {
        if col80 >= DHGR_BYTES_PER_LINE || y >= SCREEN_HEIGHT {
            return;
        }
        let idx = hgr_line_offset(y) + (col80 >> 1);
        if (col80 & 1) == 0 {
            self.aux[idx] = val & 0x7F;
        } else {
            self.main[idx] = val & 0x7F;
        }
    }

    /// Reads a byte at display column `0..80`.
    #[inline]
    pub fn read_byte(&self, col80: usize, y: usize) -> u8 {
        if col80 >= DHGR_BYTES_PER_LINE || y >= SCREEN_HEIGHT {
            return 0;
        }
        let idx = hgr_line_offset(y) + (col80 >> 1);
        if (col80 & 1) == 0 {
            self.aux[idx]
        } else {
            self.main[idx]
        }
    }

    /// Sets a single 140x192 4-bit color pixel `(cx, y)` in DHGR RAM.
    pub fn set_color_pixel(&mut self, cx: usize, y: usize, color: u8) {
        if cx >= DHGR_COLOR_WIDTH || y >= SCREEN_HEIGHT {
            return;
        }
        let start_dot = cx * 4;
        for bit_i in 0..4 {
            let dot = start_dot + bit_i;
            let col80 = dot / 7;
            let bit_pos = dot % 7;
            let cur = self.read_byte(col80, y);
            let next = if ((color >> bit_i) & 1) != 0 {
                cur | (1 << bit_pos)
            } else {
                cur & !(1 << bit_pos)
            };
            self.write_byte(col80, y, next);
        }
    }

    /// Renders this DHGR page into a 560x192 RGBA framebuffer.
    pub fn render_rgba(&self, out: &mut [u8], color_mode: bool) {
        debug_assert_eq!(out.len(), SCREEN_WIDTH * SCREEN_HEIGHT * 4);

        let mut dots = [0u8; SCREEN_WIDTH];

        for y in 0..SCREEN_HEIGHT {
            let line_base = hgr_line_offset(y);
            let mut dot_idx = 0;

            for col40 in 0..HGR_BYTES_PER_LINE {
                let aux_b = self.aux[line_base + col40];
                for bit in 0..7 {
                    dots[dot_idx] = (aux_b >> bit) & 1;
                    dot_idx += 1;
                }
                let main_b = self.main[line_base + col40];
                for bit in 0..7 {
                    dots[dot_idx] = (main_b >> bit) & 1;
                    dot_idx += 1;
                }
            }

            let row_offset = y * SCREEN_WIDTH * 4;
            let row = &mut out[row_offset..row_offset + SCREEN_WIDTH * 4];
            if !color_mode {
                write_mono_line(row, &dots);
                continue;
            }

            // 140x192 16-color NTSC decoding (4 dots per color pixel)
            for (pixels, bits) in row.chunks_exact_mut(16).zip(dots.chunks_exact(4)) {
                let nibble = bits[0] | (bits[1] << 1) | (bits[2] << 2) | (bits[3] << 3);
                let rgba = DHGR_PALETTE[usize::from(nibble)];
                for pixel in pixels.chunks_exact_mut(4) {
                    pixel.copy_from_slice(&rgba);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dhgr_roundtrips_all_16_colors() {
        let mut page = DhgrPage::new();
        for c in 0..16u8 {
            page.set_color_pixel(usize::from(c), 0, c);
        }

        let mut rgba = vec![0u8; SCREEN_WIDTH * SCREEN_HEIGHT * 4];
        page.render_rgba(&mut rgba, true);

        for (pixels, color) in rgba.chunks_exact(16).zip(DHGR_PALETTE) {
            for pixel in pixels.chunks_exact(4) {
                assert_eq!(pixel, color);
            }
        }
    }
}
