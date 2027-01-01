//! Apple II Single Hi-Res (HGR) graphics buffer and NTSC artifact decoder.
//!
//! Gameplay in Prince of Persia (`HIRES.S`, `GRAFIX.S`, `HRTABLES.S`) uses
//! Apple II Single Hi-Res graphics:
//! - 280x192 logical pixels (40 bytes per scanline, 7 pixels per byte + bit 7 palette shift)
//! - 8192 bytes per video page (`$2000..=$3FFF` Page 1, `$4000..=$5FFF` Page 2)
//! - Non-linear interleaved scanline addressing (`YLO` / `YHI` tables in `HRTABLES.S`).

use super::palette::{DHGR_PALETTE, HGR_BLACK, HGR_WHITE, Rgba};
use super::{SCREEN_HEIGHT, SCREEN_WIDTH, write_mono_line};

pub const HGR_PAGE_SIZE: usize = 8192;
pub const HGR_BYTES_PER_LINE: usize = 40;
pub const HGR_LOGICAL_WIDTH: usize = 280;

/// Blit opacity/raster modes corresponding to `HIRES.S` (`OPACITY` codes `0..=5`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum HiresOp {
    And = 0,
    Ora = 1,
    Sta = 2,
    /// Special XOR (`LayXOR` / `MLayXOR`): OR at `offset`, then XOR shifted 1 bit.
    Eor = 3,
    /// Mask & OR (`LayMask` / `MLayMask`): AND with 1-px expanded `MASKTAB`, then OR sprite.
    Mask = 4,
    /// Visible mask (`OPACITY = 5`): stores mask instead of ANDing, then ORs sprite.
    VisibleMask = 5,
}

impl HiresOp {
    pub const fn from_u8(v: u8) -> Self {
        match v & 0x7F {
            0 => Self::And,
            1 => Self::Ora,
            2 => Self::Sta,
            3 => Self::Eor,
            4 => Self::Mask,
            _ => Self::VisibleMask,
        }
    }
}

/// Computes the exact Apple II Hi-Res scanline byte offset within an 8KB page.
///
/// Matches the `YLO`/`YHI` lookup tables generated in `HRTABLES.S`.
#[inline]
pub const fn hgr_line_offset(y: usize) -> usize {
    debug_assert!(y < SCREEN_HEIGHT);
    ((y & 0x07) << 10) | ((y & 0x38) << 4) | ((y >> 6) * HGR_BYTES_PER_LINE)
}

/// An 8KB Apple II Hi-Res memory page (`$2000` or `$4000`).
#[derive(Clone)]
pub struct HgrPage {
    pub ram: [u8; HGR_PAGE_SIZE],
}

impl Default for HgrPage {
    fn default() -> Self {
        Self::new()
    }
}

impl HgrPage {
    pub const fn new() -> Self {
        Self {
            ram: [0x80; HGR_PAGE_SIZE], // black2 (high bit set), matching HIRES.S CLS
        }
    }

    /// Clears the entire HGR page (`0x80` = black2 in `HIRES.S` `CLS`).
    pub fn clear(&mut self, fill: u8) {
        self.ram.fill(fill);
    }

    #[inline]
    pub fn read_byte(&self, x_byte: usize, y: usize) -> u8 {
        if x_byte < HGR_BYTES_PER_LINE && y < SCREEN_HEIGHT {
            self.ram[hgr_line_offset(y) + x_byte]
        } else {
            0x80
        }
    }

    #[inline]
    pub fn write_byte(&mut self, x_byte: usize, y: usize, val: u8) {
        if x_byte < HGR_BYTES_PER_LINE && y < SCREEN_HEIGHT {
            self.ram[hgr_line_offset(y) + x_byte] = val;
        }
    }

    /// Copies all 8KB from `src` into `self` (`COPYSCRN` in `HIRES.S`).
    pub fn copy_from(&mut self, src: &HgrPage) {
        self.ram.copy_from_slice(&src.ram);
    }

    /// Renders this HGR page into a 560x192 RGBA framebuffer.
    pub fn render_rgba(&self, out: &mut [u8], color_mode: bool) {
        self.render_rgba_ex(out, color_mode, false);
    }

    /// Renders this HGR page with optional `INVERTY` vertical flip (`HIRES.S:2098`, Level 9 potion #4).
    pub fn render_rgba_ex(&self, out: &mut [u8], color_mode: bool, inverted: bool) {
        debug_assert_eq!(out.len(), SCREEN_WIDTH * SCREEN_HEIGHT * 4);

        let mut dots = [0u8; SCREEN_WIDTH];

        for y in 0..SCREEN_HEIGHT {
            dots.fill(0);
            let src_y = if inverted { SCREEN_HEIGHT - 1 - y } else { y };
            let line_base = hgr_line_offset(src_y);

            // Expand 40 bytes into 560 half-dots (7 pixels * 2 half-dots, optional +1 shift).
            for col in 0..HGR_BYTES_PER_LINE {
                let byte = self.ram[line_base + col];
                let shift = usize::from((byte & 0x80) != 0);
                let base_x = col * 14;

                for bit in 0..7 {
                    if ((byte >> bit) & 1) != 0 {
                        let d0 = base_x + bit * 2 + shift;
                        if d0 < SCREEN_WIDTH {
                            dots[d0] = 1;
                        }
                        if d0 + 1 < SCREEN_WIDTH {
                            dots[d0 + 1] = 1;
                        }
                    }
                }
            }

            let row_offset = y * SCREEN_WIDTH * 4;
            let row = &mut out[row_offset..row_offset + SCREEN_WIDTH * 4];
            if !color_mode {
                write_mono_line(row, &dots);
                continue;
            }

            // Authentic Apple II NTSC 4-dot phase decoder:
            // - 3+ consecutive lit half-dots (adjacent HGR pixels) -> crisp White
            // - Repeating 2-on / 2-off carrier (`0xD5`, `0xAA`, `0x55`, `0x2A`) -> solid NTSC color
            // - Isolated 2-dot pulse -> its exact phase color without dark bleeding into black
            for (x, pixel) in row.chunks_exact_mut(4).enumerate() {
                let cur = dots[x];
                let prev = if x > 0 { dots[x - 1] } else { 0 };
                let prev2 = if x > 1 { dots[x - 2] } else { 0 };
                let next = if x + 1 < SCREEN_WIDTH { dots[x + 1] } else { 0 };
                let next2 = if x + 2 < SCREEN_WIDTH { dots[x + 2] } else { 0 };

                let rgba = if cur != 0 {
                    let wide_run =
                        (prev != 0 && (prev2 != 0 || next != 0)) || (next != 0 && next2 != 0);
                    if wide_run {
                        HGR_WHITE
                    } else {
                        decode_ntsc_phase(&dots, x)
                    }
                } else {
                    // Inside a continuing NTSC chroma carrier (e.g. `1,1,0,0,1,1`)?
                    let in_carrier = (prev != 0 && next2 != 0) || (prev2 != 0 && next != 0);
                    if in_carrier {
                        decode_ntsc_phase(&dots, x)
                    } else {
                        HGR_BLACK
                    }
                };

                pixel.copy_from_slice(&rgba);
            }
        }
    }
}

/// Decodes the 4-dot NTSC phase-aligned color nibble centered around `x`
/// using the Apple II 16-color NTSC palette (`0x3`=Violet, `0x6`=Blue, `0x9`=Orange, `0xC`=Green).
#[inline]
fn decode_ntsc_phase(dots: &[u8; SCREEN_WIDTH], x: usize) -> Rgba {
    let mut nibble = 0u8;
    // Sample 4 consecutive dots [x-1, x, x+1, x+2] and place each bit at its NTSC phase (pos & 3).
    for delta in -1isize..=2isize {
        let pos = x as isize + delta;
        if pos >= 0 && (pos as usize) < SCREEN_WIDTH && dots[pos as usize] != 0 {
            nibble |= 1 << ((pos as usize) & 3);
        }
    }
    DHGR_PALETTE[usize::from(nibble)]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::video::palette::{HGR_BLUE, HGR_GREEN, HGR_ORANGE, HGR_VIOLET};

    #[test]
    fn scanline_offsets_match_apple_ii_hardware() {
        assert_eq!(hgr_line_offset(0), 0x0000);
        assert_eq!(hgr_line_offset(1), 0x0400);
        assert_eq!(hgr_line_offset(7), 0x1C00);
        assert_eq!(hgr_line_offset(8), 0x0080);
        assert_eq!(hgr_line_offset(64), 0x0028);
        assert_eq!(hgr_line_offset(128), 0x0050);
        assert_eq!(hgr_line_offset(191), 0x1FD0);
    }

    #[test]
    fn a_three_dot_run_is_white_at_both_ends_and_the_center() {
        let mut page = HgrPage::new();
        // The shifted last pixel of one byte overlaps the next unshifted pixel.
        page.write_byte(0, 0, 0xc0);
        page.write_byte(1, 0, 0x01);
        let mut rgba = vec![0; SCREEN_WIDTH * SCREEN_HEIGHT * 4];
        page.render_rgba(&mut rgba, true);
        let expected = [HGR_BLACK, HGR_WHITE, HGR_WHITE, HGR_WHITE, HGR_BLACK];
        assert_eq!(&rgba[12 * 4..17 * 4], expected.as_flattened());
    }

    #[test]
    fn hgr_renders_solid_ntsc_color_bands() {
        let mut page = HgrPage::new();
        page.clear(0x00);
        // Solid Violet (0x55), Green (0x2A), Blue (0xD5), Orange (0xAA) across even/odd columns
        page.write_byte(0, 0, 0x55);
        page.write_byte(1, 0, 0x2A); // continuation of Violet across 7-bit boundary!

        page.write_byte(0, 1, 0x2A);
        page.write_byte(1, 1, 0x55); // continuation of Green

        page.write_byte(0, 2, 0xD5);
        page.write_byte(1, 2, 0xAA); // continuation of Blue

        page.write_byte(0, 3, 0xAA);
        page.write_byte(1, 3, 0xD5); // continuation of Orange

        let mut rgba = vec![0u8; SCREEN_WIDTH * SCREEN_HEIGHT * 4];
        page.render_rgba(&mut rgba, true);

        let px = |x: usize, y: usize| -> [u8; 4] {
            let i = (y * SCREEN_WIDTH + x) * 4;
            [rgba[i], rgba[i + 1], rgba[i + 2], rgba[i + 3]]
        };

        // Solid carrier interior (dots 4..20) should have zero black pinstripes
        for x in 4..20 {
            assert_eq!(px(x, 0), HGR_VIOLET, "violet mismatch at x={x}");
            assert_eq!(px(x, 1), HGR_GREEN, "green mismatch at x={x}");
            assert_eq!(px(x, 2), HGR_BLUE, "blue mismatch at x={x}");
            assert_eq!(px(x, 3), HGR_ORANGE, "orange mismatch at x={x}");
        }
    }
}
