//! Apple II Prince of Persia `IMG.*` binary image table parser (`HIRES.S`, `GRAFIX.S`).
//!
//! Original on-disk format (`01 POP Source/Images/IMG.*`):
//! - Byte `0`: image count `N` (1-based IDs `1..=N`)
//! - Bytes `1 ..= 2*N`: `N` little-endian 16-bit pointers based at `$6000`
//! - Bytes `2*N + 1 ..= 2*N + 2`: end-of-table pointer (`$6000 + end_offset`)
//! - Each sprite at `ptr - $6000`:
//!   - Byte `0`: `width` in HGR bytes (1 byte = 7 pixels)
//!   - Byte `1`: `height` in scanlines
//!   - Bytes `2 .. 2 + width * height`: HGR bytes (bit 7 set), stored left-to-right,
//!     **bottom-to-top** (row 0 is drawn at `YCO`, row `height - 1` at `YCO - height + 1`).

/// Standard 6502 assembly origin for `IMG.*` pointer tables on disk.
pub const IMG_TABLE_BASE_ADDR: u16 = 0x6000;

/// A single decoded Apple II HGR sprite from an `IMG.*` table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sprite {
    /// Width in Apple II HGR bytes (7 pixels per byte).
    pub width: u8,
    /// Height in scanlines.
    pub height: u8,
    /// Raw HGR bytes (`width * height`), stored left-to-right, bottom-to-top.
    pub data: Vec<u8>,
}

impl Sprite {
    pub fn new(width: u8, height: u8, data: Vec<u8>) -> Result<Self, &'static str> {
        let expected = usize::from(width) * usize::from(height);
        if data.len() != expected {
            return Err("sprite byte length does not match width * height");
        }
        Ok(Self {
            width,
            height,
            data,
        })
    }

    /// Returns the slice for row `row_from_bottom` (`0` = bottom scanline `YCO`).
    #[inline]
    pub fn row(&self, row_from_bottom: usize) -> &[u8] {
        let w = usize::from(self.width);
        let start = row_from_bottom * w;
        &self.data[start..start + w]
    }
}

/// Parsed Apple II `IMG.*` image table containing 1-based indexed sprites.
#[derive(Debug, Clone, Default)]
pub struct ImageTable {
    sprites: Vec<Sprite>,
}

impl ImageTable {
    /// Parses a raw `IMG.*` binary file from `01 POP Source/Images/`.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, String> {
        if bytes.is_empty() {
            return Err("empty image table".to_string());
        }

        let count = usize::from(bytes[0]);
        let ptr_table_end = 1 + count * 2;
        if bytes.len() < ptr_table_end {
            return Err(format!(
                "truncated pointer table: need at least {ptr_table_end} bytes, got {}",
                bytes.len()
            ));
        }

        let mut sprites = Vec::with_capacity(count);
        for i in 0..count {
            let p_off = 1 + i * 2;
            let addr = u16::from_le_bytes([bytes[p_off], bytes[p_off + 1]]);
            if addr < IMG_TABLE_BASE_ADDR {
                return Err(format!(
                    "image #{}: address 0x{addr:04X} below base 0x{IMG_TABLE_BASE_ADDR:04X}",
                    i + 1
                ));
            }
            let off = usize::from(addr - IMG_TABLE_BASE_ADDR);
            if off + 2 > bytes.len() {
                return Err(format!(
                    "image #{}: header offset 0x{off:X} out of bounds (len={})",
                    i + 1,
                    bytes.len()
                ));
            }

            let width = bytes[off];
            let height = bytes[off + 1];
            let payload_len = usize::from(width) * usize::from(height);
            let payload_start = off + 2;
            let payload_end = payload_start + payload_len;
            if payload_end > bytes.len() {
                return Err(format!(
                    "image #{}: payload {}..{} out of bounds (len={})",
                    i + 1,
                    payload_start,
                    payload_end,
                    bytes.len()
                ));
            }

            sprites.push(Sprite {
                width,
                height,
                data: bytes[payload_start..payload_end].to_vec(),
            });
        }

        Ok(Self { sprites })
    }

    /// Number of sprites in the table.
    pub fn len(&self) -> usize {
        self.sprites.len()
    }

    pub fn is_empty(&self) -> bool {
        self.sprites.is_empty()
    }

    /// Looks up a sprite by 1-based Apple II image ID (`1..=len()`), matching `HIRES.S` `setimage`.
    pub fn get(&self, image_id: u8) -> Option<&Sprite> {
        let idx = usize::from(image_id).checked_sub(1)?;
        self.sprites.get(idx)
    }

    /// Iterates over `(1-based id, &Sprite)`.
    pub fn iter(&self) -> impl Iterator<Item = (u8, &Sprite)> {
        self.sprites
            .iter()
            .enumerate()
            .map(|(i, s)| ((i + 1) as u8, s))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_synthetic_image_table() {
        // 1 sprite at $6005: width=2, height=2, data=[0x81, 0x82, 0x83, 0x84]
        let raw = [
            1u8, // count
            0x05, 0x60, // ptr[0] = $6005
            0x0B, 0x60, // end ptr = $600B
            2, 2, // w=2, h=2
            0x81, 0x82, 0x83, 0x84,
        ];
        let table = ImageTable::from_bytes(&raw).expect("valid image table");
        assert_eq!(table.len(), 1);
        assert!(table.get(0).is_none());
        let sp = table.get(1).expect("image #1");
        assert_eq!(sp.width, 2);
        assert_eq!(sp.height, 2);
        assert_eq!(sp.row(0), &[0x81, 0x82]);
        assert_eq!(sp.row(1), &[0x83, 0x84]);
    }
}
