//! Lookup tables and bit operations faithfully ported from `HRTABLES.S`.

/// Left-edge screen preservation masks indexed by bit offset `0..=6` (`AMASKS`).
pub const AMASKS: [u8; 7] = [
    0b1000_0000,
    0b1000_0001,
    0b1000_0011,
    0b1000_0111,
    0b1000_1111,
    0b1001_1111,
    0b1011_1111,
];

/// Right-edge screen preservation masks indexed by bit offset `0..=6` (`BMASKS`).
pub const BMASKS: [u8; 7] = [
    0b1111_1111,
    0b1111_1110,
    0b1111_1100,
    0b1111_1000,
    0b1111_0000,
    0b1110_0000,
    0b1100_0000,
];

/// `SHIFTn`: Shifts a 7-bit HGR image byte right by `offset` (`0..=6`) pixels
/// (i.e. left-shifts LSB-first screen bits), returning the shifted byte with bit 7 set.
#[inline]
pub const fn shift_byte(byte: u8, offset: u8) -> u8 {
    debug_assert!(offset < 7);
    (((byte & 0x7F) << offset) & 0x7F) | 0x80
}

/// `CARRYn`: Returns the overflow bits carried into the next byte to the right
/// when shifting by `offset` (`0..=6`), with bit 7 clear.
#[inline]
pub const fn carry_byte(byte: u8, offset: u8) -> u8 {
    debug_assert!(offset < 7);
    if offset == 0 {
        0
    } else {
        (byte & 0x7F) >> (7 - offset)
    }
}

/// `MIRROR`: Reverses bits `0..=6` of an HGR image byte and sets bit 7.
#[inline]
pub const fn mirror_byte(byte: u8) -> u8 {
    let b = byte & 0x7F;
    let rev = ((b & 0x01) << 6)
        | ((b & 0x02) << 4)
        | ((b & 0x04) << 2)
        | (b & 0x08)
        | ((b & 0x10) >> 2)
        | ((b & 0x20) >> 4)
        | ((b & 0x40) >> 6);
    rev | 0x80
}

/// `MASKTAB`: Computes the 1-pixel expanded AND-mask (with bit 7 set) for a
/// 7-bit HGR image byte, giving sprites a crisp 1-pixel black silhouette outline.
#[inline]
pub const fn mask_byte(byte: u8) -> u8 {
    let b = byte & 0x7F;
    let dilated = b | ((b << 1) & 0x7F) | (b >> 1);
    (!dilated & 0x7F) | 0x80
}

/// `shiftoffset` in `HIRES.S`: shifts bit offset 1 bit right for special XOR,
/// or 1 bit left if already at offset 6.
#[inline]
pub const fn shift_offset_xor(offset: u8) -> u8 {
    if offset >= 6 { offset - 1 } else { offset + 1 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shift_and_carry_match_hrtables() {
        assert_eq!(shift_byte(0x81, 0), 0x81);
        assert_eq!(carry_byte(0x81, 0), 0x00);

        assert_eq!(shift_byte(0xC0, 1), 0x80);
        assert_eq!(carry_byte(0xC0, 1), 0x01);

        assert_eq!(shift_byte(0xFF, 6), 0xC0);
        assert_eq!(carry_byte(0xFF, 6), 0x3F);
    }

    #[test]
    fn mirror_matches_hrtables() {
        assert_eq!(mirror_byte(0x80), 0x80);
        assert_eq!(mirror_byte(0x81), 0xC0);
        assert_eq!(mirror_byte(0x82), 0xA0);
        assert_eq!(mirror_byte(0x83), 0xE0);
        assert_eq!(mirror_byte(0xFF), 0xFF);
        for b in 0..128u8 {
            assert_eq!(mirror_byte(mirror_byte(b | 0x80)), b | 0x80);
        }
    }

    #[test]
    fn mask_matches_hrtables_samples() {
        assert_eq!(mask_byte(0x80), 0xFF);
        assert_eq!(mask_byte(0x81), 0xFC);
        assert_eq!(mask_byte(0x82), 0xF8);
        assert_eq!(mask_byte(0x84), 0xF1);
        assert_eq!(mask_byte(0x88), 0xE3);
        assert_eq!(mask_byte(0x90), 0xC7);
        assert_eq!(mask_byte(0xA0), 0x8F);
        assert_eq!(mask_byte(0xC0), 0x9F);
    }
}
