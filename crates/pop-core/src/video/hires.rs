//! Faithful Rust port of `HIRES.S` (`LAY`, `MLAY`, `FASTLAY`, `FASTMASK`,
//! `FASTBLACK`, `LAYRSAVE`, `PEEL`, `CROP`).
//!
//! Coordinates match `HRPARAMS.S` / `HIRES.S`:
//! - `xco`: HGR byte column (`0..40`, signed so sprites can enter from left edge)
//! - `yco`: **bottom** scanline (`0..191`, or `>= botcut` when bottom is offscreen)
//! - `offset`: horizontal sub-byte shift right in pixels (`0..=6`)
//! - When `mirror == true`, `xco` is the bottom-right corner (`xco -= width` before cropping).

use super::SCREEN_HEIGHT;
use super::hgr::{HGR_BYTES_PER_LINE, HgrPage, HiresOp};
use super::sprite::Sprite;
use super::tables::{
    AMASKS, BMASKS, carry_byte, mask_byte, mirror_byte, shift_byte, shift_offset_xor,
};

/// Screen clipping rectangle (`LEFTCUT`, `RIGHTCUT`, `TOPCUT`, `BOTCUT` in `HRPARAMS.S`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClipRect {
    /// Leftmost usable HGR byte column (inclusive, normally `0`).
    pub left: i16,
    /// Rightmost usable HGR byte column + 1 (exclusive, normally `40`).
    pub right: i16,
    /// Topmost usable scanline (inclusive, normally `0`).
    pub top: i16,
    /// Bottommost usable scanline + 1 (exclusive, normally `192`).
    pub bottom: i16,
}

impl Default for ClipRect {
    fn default() -> Self {
        Self::FULL_SCREEN
    }
}

impl ClipRect {
    pub const FULL_SCREEN: Self = Self {
        left: 0,
        right: HGR_BYTES_PER_LINE as i16,
        top: 0,
        bottom: SCREEN_HEIGHT as i16,
    };
}

/// Parameters for `lay` and `layrsave`, mirroring `HRPARAMS.S`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BlitParams {
    pub xco: i16,
    pub yco: i16,
    /// Bit shift right (`0..=6`).
    pub offset: u8,
    pub op: HiresOp,
    /// Bit 7 of `OPACITY` in `HIRES.S`: horizontally mirrors sprite with `xco` as right edge.
    pub mirror: bool,
    pub clip: ClipRect,
}

impl BlitParams {
    pub const fn new(xco: i16, yco: i16, offset: u8, op: HiresOp) -> Self {
        Self {
            xco,
            yco,
            offset,
            op,
            mirror: false,
            clip: ClipRect::FULL_SCREEN,
        }
    }

    pub const fn mirrored(mut self, mirror: bool) -> Self {
        self.mirror = mirror;
        self
    }

    pub const fn with_clip(mut self, clip: ClipRect) -> Self {
        self.clip = clip;
        self
    }
}

/// Saved background rectangle captured by `LAYRSAVE` and restored by `PEEL`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PeelEntry {
    pub xco: usize,
    pub yco: usize,
    pub width: usize,
    pub height: usize,
    /// Stored left-to-right, bottom-to-top (`width * height` bytes), identical to `HIRES.S`.
    pub data: Vec<u8>,
}

/// Per-frame peel buffer (`peelbuf1` / `peelbuf2` in `HIRES.S`).
#[derive(Debug, Default, Clone)]
pub struct PeelBuffer {
    entries: Vec<PeelEntry>,
}

impl PeelBuffer {
    pub const fn new() -> Self {
        Self {
            entries: Vec::new(),
        }
    }

    pub fn clear(&mut self) {
        self.entries.clear();
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Saves the background rectangle behind a sprite (`LAYRSAVE` in `HIRES.S`).
    ///
    /// Width is expanded by +1 byte to cover bit-shift right carryover.
    pub fn layrsave(&mut self, page: &HgrPage, sprite: &Sprite, params: BlitParams) -> bool {
        let mut xco = params.xco;
        let orig_w = i16::from(sprite.width);
        if params.mirror {
            xco -= orig_w;
        }
        // Extra byte to cover right-shift carry (`inc WIDTH` in LAYRSAVE).
        let save_w = orig_w + 1;
        let Some(crop) = crop_rect(
            xco,
            params.yco,
            save_w,
            i16::from(sprite.height),
            params.clip,
        ) else {
            return false;
        };
        if crop.vis_width == 0 || crop.vis_height == 0 {
            return false;
        }

        let mut data = Vec::with_capacity(crop.vis_width * crop.vis_height);
        for row_i in 0..crop.vis_height {
            let y = crop.yco - row_i;
            for dx in 0..crop.vis_width {
                data.push(page.read_byte(crop.xco + dx, y));
            }
        }

        self.entries.push(PeelEntry {
            xco: crop.xco,
            yco: crop.yco,
            width: crop.vis_width,
            height: crop.vis_height,
            data,
        });
        true
    }

    /// Restores all saved background rectangles in LIFO order (`PEEL` in `HIRES.S`)
    /// and clears the peel buffer.
    pub fn peel_all(&mut self, page: &mut HgrPage) {
        for entry in self.entries.drain(..).rev() {
            peel_entry(page, &entry);
        }
    }
}

/// Restores a single `PeelEntry` to the HGR page (`PEEL` -> `fastlaySTA`).
pub fn peel_entry(page: &mut HgrPage, entry: &PeelEntry) {
    for row_i in 0..entry.height {
        if row_i > entry.yco {
            break;
        }
        let y = entry.yco - row_i;
        let row_start = row_i * entry.width;
        for dx in 0..entry.width {
            page.write_byte(entry.xco + dx, y, entry.data[row_start + dx]);
        }
    }
}

/// Result of `CROP` in `HIRES.S`.
#[derive(Debug, Clone, Copy)]
struct CropResult {
    /// Bottommost visible scanline (`0..192`).
    yco: usize,
    /// Number of visible scanlines.
    vis_height: usize,
    /// Number of bottom sprite rows skipped because `yco >= clip.bottom`.
    skip_bottom_rows: usize,
    /// Leftmost visible byte column (`0..40`).
    xco: usize,
    /// Number of visible sprite bytes (excluding carry byte).
    vis_width: usize,
    /// Number of sprite bytes clipped off the left edge.
    off_left: usize,
    /// True if the extra carry byte to the right is offscreen.
    carry_off_right: bool,
}

fn crop_rect(xco: i16, yco: i16, width: i16, height: i16, clip: ClipRect) -> Option<CropResult> {
    if width <= 0 || height <= 0 {
        return None;
    }

    let left_cut = clip.left.clamp(0, HGR_BYTES_PER_LINE as i16);
    let right_cut = clip.right.clamp(left_cut, HGR_BYTES_PER_LINE as i16);
    let top_cut = clip.top.clamp(0, SCREEN_HEIGHT as i16);
    let bot_cut = clip.bottom.clamp(top_cut, SCREEN_HEIGHT as i16);

    // Vertical range of sprite is [sprite_top ..= yco] (inclusive).
    let sprite_top = yco - height + 1;
    if yco < top_cut || sprite_top >= bot_cut {
        return None;
    }

    let vis_bottom = yco.min(bot_cut - 1);
    let vis_top = sprite_top.max(top_cut);
    if vis_bottom < vis_top {
        return None;
    }

    let skip_bottom_rows = (yco - vis_bottom) as usize;
    let vis_height = (vis_bottom - vis_top + 1) as usize;

    // Horizontal clipping (sprite occupies [xco .. xco + width], plus 1 carry byte at xco + width).
    if xco >= right_cut || xco + width < left_cut {
        return None;
    }

    let (vis_xco, off_left, vis_width, carry_off_right) = if xco < left_cut {
        let off_left = (left_cut - xco) as usize;
        // Note: in HIRES.S, `vis_width` may be 0 if only the carry byte lands at `left_cut`!
        let rem = width - off_left as i16;
        if rem < 0 {
            return None;
        }
        let max_vis = (right_cut - left_cut) as usize;
        let vis_w = (rem as usize).min(max_vis);
        let carry_off = (left_cut as usize + vis_w) >= (right_cut as usize);
        (left_cut as usize, off_left, vis_w, carry_off)
    } else {
        let max_vis = (right_cut - xco) as usize;
        if (width as usize) < max_vis {
            (xco as usize, 0, width as usize, false)
        } else {
            (xco as usize, 0, max_vis, true)
        }
    };

    Some(CropResult {
        yco: vis_bottom as usize,
        vis_height,
        skip_bottom_rows,
        xco: vis_xco,
        vis_width,
        off_left,
        carry_off_right,
    })
}

/// General sprite blitter (`LAY` / `MLAY` in `HIRES.S`).
///
/// Supports arbitrary `0..=6` bit shifting, horizontal mirroring, 4-side clipping,
/// and all 6 Apple II `OPACITY` modes (`And`, `Ora`, `Sta`, `Eor`, `Mask`, `VisibleMask`).
pub fn lay(page: &mut HgrPage, sprite: &Sprite, params: BlitParams) {
    let offset = params.offset % 7;
    let w = i16::from(sprite.width);
    let h = i16::from(sprite.height);
    let xco = if params.mirror {
        params.xco - w
    } else {
        params.xco
    };

    let Some(crop) = crop_rect(xco, params.yco, w, h, params.clip) else {
        return;
    };

    // Helper to fetch byte `col` (`0..width`) of a row, applying mirror if enabled.
    let fetch_byte = |row: &[u8], col: usize| -> u8 {
        if params.mirror {
            mirror_byte(row[usize::from(sprite.width) - 1 - col])
        } else {
            row[col]
        }
    };

    match params.op {
        HiresOp::And | HiresOp::Ora | HiresOp::Sta => {
            lay_gen(page, sprite, &crop, offset, params.op, fetch_byte);
        }
        HiresOp::Mask | HiresOp::VisibleMask => {
            lay_mask(page, sprite, &crop, offset, params.op, fetch_byte);
        }
        HiresOp::Eor => {
            lay_xor(page, sprite, &crop, offset, fetch_byte);
        }
    }
}

fn lay_gen<F>(
    page: &mut HgrPage,
    sprite: &Sprite,
    crop: &CropResult,
    offset: u8,
    op: HiresOp,
    fetch: F,
) where
    F: Fn(&[u8], usize) -> u8,
{
    let amask = AMASKS[usize::from(offset)];
    let bmask = BMASKS[usize::from(offset)];

    for row_i in 0..crop.vis_height {
        let y = crop.yco - row_i;
        let row = sprite.row(crop.skip_bottom_rows + row_i);

        let mut carry = if crop.off_left > 0 {
            let prev_b = fetch(row, crop.off_left - 1);
            carry_byte(prev_b, offset)
        } else {
            page.read_byte(crop.xco, y) & amask
        };

        for dx in 0..crop.vis_width {
            let src_b = fetch(row, crop.off_left + dx);
            let shifted = shift_byte(src_b, offset) | carry;
            let dst = page.read_byte(crop.xco + dx, y);
            let out = apply_gen_op(op, dst, shifted);
            page.write_byte(crop.xco + dx, y, out);
            carry = carry_byte(src_b, offset);
        }

        if !crop.carry_off_right {
            let rx = crop.xco + crop.vis_width;
            let dst = page.read_byte(rx, y);
            let combined = (dst & bmask) | carry;
            let out = apply_gen_op(op, dst, combined);
            page.write_byte(rx, y, out);
        }
    }
}

#[inline]
const fn apply_gen_op(op: HiresOp, dst: u8, val: u8) -> u8 {
    match op {
        HiresOp::And => dst & val,
        HiresOp::Ora => dst | val,
        HiresOp::Sta => val,
        _ => val,
    }
}

fn lay_mask<F>(
    page: &mut HgrPage,
    sprite: &Sprite,
    crop: &CropResult,
    offset: u8,
    op: HiresOp,
    fetch: F,
) where
    F: Fn(&[u8], usize) -> u8,
{
    let amask = AMASKS[usize::from(offset)];
    let bmask = BMASKS[usize::from(offset)];
    let visible_mask = op == HiresOp::VisibleMask;

    for row_i in 0..crop.vis_height {
        let y = crop.yco - row_i;
        let row = sprite.row(crop.skip_bottom_rows + row_i);

        let (mut carry_mask, mut carry_img) = if crop.off_left > 0 {
            let prev_b = fetch(row, crop.off_left - 1);
            let c_img = carry_byte(prev_b, offset);
            let c_msk = carry_byte(mask_byte(prev_b), offset);
            (c_msk, c_img)
        } else {
            let dst = page.read_byte(crop.xco, y);
            (amask, amask & dst)
        };

        for dx in 0..crop.vis_width {
            let src_b = fetch(row, crop.off_left + dx);
            let im_byte = shift_byte(src_b, offset) | carry_img;
            carry_img = carry_byte(src_b, offset);

            let m_raw = mask_byte(src_b);
            let m_shifted = shift_byte(m_raw, offset) | carry_mask;
            carry_mask = carry_byte(m_raw, offset);

            let dst = page.read_byte(crop.xco + dx, y);
            let masked = if visible_mask {
                m_shifted
            } else {
                dst & m_shifted
            };
            page.write_byte(crop.xco + dx, y, masked | im_byte);
        }

        if !crop.carry_off_right {
            let rx = crop.xco + crop.vis_width;
            let dst = page.read_byte(rx, y);
            let m_right = bmask | carry_mask;
            let masked = if visible_mask { m_right } else { dst & m_right };
            page.write_byte(rx, y, masked | carry_img);
        }
    }
}

fn lay_xor<F>(page: &mut HgrPage, sprite: &Sprite, crop: &CropResult, offset: u8, fetch: F)
where
    F: Fn(&[u8], usize) -> u8,
{
    let offset2 = shift_offset_xor(offset);
    let amask = AMASKS[usize::from(offset2)];

    for row_i in 0..crop.vis_height {
        let y = crop.yco - row_i;
        let row = sprite.row(crop.skip_bottom_rows + row_i);

        let (mut carry1, mut carry2) = if crop.off_left > 0 {
            let prev_b = fetch(row, crop.off_left - 1);
            (carry_byte(prev_b, offset), carry_byte(prev_b, offset2))
        } else {
            let dst = page.read_byte(crop.xco, y);
            (dst & amask, 0)
        };

        for dx in 0..crop.vis_width {
            let src_b = fetch(row, crop.off_left + dx);
            let im2 = shift_byte(src_b, offset2) | carry2;
            carry2 = carry_byte(src_b, offset2);

            let im1 = shift_byte(src_b, offset) | carry1;
            carry1 = carry_byte(src_b, offset);

            let dst = page.read_byte(crop.xco + dx, y);
            let out = ((im1 | dst) ^ im2) | 0x80;
            page.write_byte(crop.xco + dx, y, out);
        }

        if !crop.carry_off_right {
            let rx = crop.xco + crop.vis_width;
            let dst = page.read_byte(rx, y);
            let out = ((carry1 | dst) ^ carry2) | 0x80;
            page.write_byte(rx, y, out);
        }
    }
}

/// Byte-aligned fast sprite blitter (`FASTLAY` in `HIRES.S`: no offset, no mirror,
/// limited top Y-clipping, `And` / `Ora` / `Sta`).
pub fn fastlay(page: &mut HgrPage, sprite: &Sprite, xco: usize, yco: usize, op: HiresOp) {
    let w = usize::from(sprite.width);
    let h = usize::from(sprite.height);
    for row_i in 0..h {
        if row_i > yco {
            break;
        }
        let y = yco - row_i;
        if y >= SCREEN_HEIGHT {
            continue;
        }
        let row = sprite.row(row_i);
        for (dx, &src) in row.iter().enumerate().take(w) {
            let x = xco + dx;
            if x < HGR_BYTES_PER_LINE {
                let dst = page.read_byte(x, y);
                page.write_byte(x, y, apply_gen_op(op, dst, src));
            }
        }
    }
}

/// Byte-aligned fast silhouette mask (`FASTMASK` in `HIRES.S`: ANDs screen with `MASKTAB[src]`).
pub fn fastmask(page: &mut HgrPage, sprite: &Sprite, xco: usize, yco: usize) {
    let w = usize::from(sprite.width);
    let h = usize::from(sprite.height);
    for row_i in 0..h {
        if row_i > yco {
            break;
        }
        let y = yco - row_i;
        if y >= SCREEN_HEIGHT {
            continue;
        }
        let row = sprite.row(row_i);
        for (dx, &src) in row.iter().enumerate().take(w) {
            let x = xco + dx;
            if x < HGR_BYTES_PER_LINE {
                let dst = page.read_byte(x, y);
                page.write_byte(x, y, dst & mask_byte(src));
            }
        }
    }
}

/// Wipes a rectangular byte-aligned area to `fill_byte` (`FASTBLACK` in `HIRES.S`, default `0x80`).
pub fn fastblack(
    page: &mut HgrPage,
    xco: usize,
    yco: usize,
    width: usize,
    height: usize,
    fill_byte: u8,
) {
    for row_i in 0..height {
        if row_i > yco {
            break;
        }
        let y = yco - row_i;
        if y >= SCREEN_HEIGHT {
            continue;
        }
        for dx in 0..width {
            let x = xco + dx;
            if x < HGR_BYTES_PER_LINE {
                page.write_byte(x, y, fill_byte);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lay_and_peel_roundtrip_restores_background_exactly() {
        let mut page = HgrPage::new();
        for y in 0..SCREEN_HEIGHT {
            for x in 0..HGR_BYTES_PER_LINE {
                page.write_byte(x, y, 0x80 | ((x as u8 ^ y as u8) & 0x7F));
            }
        }
        let pristine = page.clone();

        let sprite = Sprite::new(2, 4, vec![0xD5, 0xAA, 0xFF, 0x81, 0xC3, 0xE7, 0x99, 0xBD])
            .expect("valid sprite");

        let mut peel = PeelBuffer::new();
        let params = BlitParams::new(10, 50, 3, HiresOp::Mask);
        assert!(peel.layrsave(&page, &sprite, params));
        lay(&mut page, &sprite, params);
        assert_ne!(page.ram, pristine.ram);

        peel.peel_all(&mut page);
        assert_eq!(page.ram, pristine.ram);
        assert!(peel.is_empty());
    }

    #[test]
    fn lay_mirror_and_clipping_do_not_panic_at_all_edges() {
        let mut page = HgrPage::new();
        let sprite = Sprite::new(3, 5, vec![0xFF; 15]).expect("valid sprite");

        for &mirror in &[false, true] {
            for &op in &[
                HiresOp::And,
                HiresOp::Ora,
                HiresOp::Sta,
                HiresOp::Eor,
                HiresOp::Mask,
            ] {
                for &x in &[-5, -1, 0, 20, 38, 39, 40, 45] {
                    for &y in &[-2, 0, 2, 100, 191, 193, 210] {
                        let p = BlitParams::new(x, y, 4, op).mirrored(mirror);
                        lay(&mut page, &sprite, p);
                    }
                }
            }
        }
    }

    #[test]
    fn lay_shift_carries_bits_into_next_byte() {
        let mut page = HgrPage::new();
        page.clear(0x80);
        // Single pixel at bit 6 (`0xC0`), shifted right by 1 -> lands at bit 0 of next byte (`0x81`)
        let sprite = Sprite::new(1, 1, vec![0xC0]).expect("valid sprite");
        lay(&mut page, &sprite, BlitParams::new(5, 10, 1, HiresOp::Sta));
        assert_eq!(page.read_byte(5, 10), 0x80);
        assert_eq!(page.read_byte(6, 10), 0x81);
    }

    #[test]
    fn fastblack_wipes_exact_rect() {
        let mut page = HgrPage::new();
        page.clear(0xFF);
        fastblack(&mut page, 2, 10, 3, 4, 0x80);
        for y in 7..=10 {
            for x in 2..5 {
                assert_eq!(page.read_byte(x, y), 0x80);
            }
            assert_eq!(page.read_byte(1, y), 0xFF);
            assert_eq!(page.read_byte(5, y), 0xFF);
        }
        assert_eq!(page.read_byte(2, 6), 0xFF);
        assert_eq!(page.read_byte(2, 11), 0xFF);
    }
}
