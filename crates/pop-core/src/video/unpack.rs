//! Apple II screen unpackers faithfully ported from `UNPACK.S`:
//! - `sng_expand`: DRAZ Single Hi-Res RLE (`SNGEXPAND`, e.g. `PAC.PROOM`)
//! - `dbl_expand`: Robert A. Cook Double Hi-Res column RLE (`DBLEXPAND`)
//! - `delta_expand`: Double Hi-Res delta overlay (`DeltaExp`).

use super::SCREEN_HEIGHT;
use super::dhgr::{DHGR_BYTES_PER_LINE, DhgrPage};
use super::hgr::{HGR_BYTES_PER_LINE, HgrPage};

const SNG_ESCAPE: u8 = 0xFE;

/// `SNGEXPAND` (`UNPACK.S` lines 115-220): unpacks a DRAZ-crunched Single Hi-Res
/// screen (such as `PAC.PROOM`) into an `HgrPage`.
///
/// Writes column `39` down to `0`, scanline `191` down to `0` with bit 7 set (`| 0x80`).
pub fn sng_expand(data: &[u8], page: &mut HgrPage) -> usize {
    decode_single(data, page).unwrap_or_else(|read| read)
}

/// Decode a complete single-hires screen without exposing a partial background.
pub fn try_sng_expand(data: &[u8]) -> Option<HgrPage> {
    let mut page = HgrPage::new();
    decode_single(data, &mut page).ok()?;
    Some(page)
}

fn decode_single(data: &[u8], page: &mut HgrPage) -> Result<usize, usize> {
    let mut src = 0usize;
    let mut run_rem: usize = 0;
    let mut run_val: u8 = 0;

    for col in (0..HGR_BYTES_PER_LINE).rev() {
        for y in (0..SCREEN_HEIGHT).rev() {
            let byte = if run_rem > 0 {
                run_rem -= 1;
                run_val
            } else {
                let b = *data.get(src).ok_or(src)?;
                src += 1;
                if b == SNG_ESCAPE {
                    let count_raw = *data.get(src).ok_or(src)?;
                    src += 1;
                    let val = *data.get(src).ok_or(src)?;
                    src += 1;
                    let count = if count_raw == 0 {
                        256
                    } else {
                        usize::from(count_raw)
                    };
                    run_val = val;
                    run_rem = count - 1;
                    val
                } else {
                    b
                }
            };
            page.write_byte(col, y, byte | 0x80);
        }
    }
    Ok(src)
}

/// Expand as many complete commands as possible, returning the bytes consumed.
/// Use [`try_dbl_expand`] when a partial screen must not be displayed.
pub fn dbl_expand(data: &[u8], page: &mut DhgrPage) -> usize {
    decode_double(data, page).unwrap_or_else(|read| read)
}

/// Decode a complete screen, leaving the page unchanged on failure. The byte
/// count excludes any padding after the last column.
pub fn try_dbl_expand(data: &[u8], page: &mut DhgrPage) -> Option<usize> {
    let mut decoded = page.clone();
    let read = decode_double(data, &mut decoded).ok()?;
    *page = decoded;
    Some(read)
}

// Both decoders return the input position on success or failure, so the
// partial-screen APIs can still report how far they got.
fn decode_double(data: &[u8], page: &mut DhgrPage) -> Result<usize, usize> {
    // DBLEXPAND skips the crunch type, then expands the even and odd rows
    // separately for each of the 80 columns (UNPACK.S:246–277,364–435).
    let mut src = 1;
    if data.is_empty() {
        return Err(0);
    }
    for col in 0..DHGR_BYTES_PER_LINE {
        for parity in 0..2 {
            let mut row = 0;
            while row < SCREEN_HEIGHT / 2 {
                let byte = *data.get(src).ok_or(src)?;
                src += 1;
                let count = if byte & 0x80 == 0 {
                    1
                } else {
                    let count = usize::from(*data.get(src).ok_or(src)?);
                    src += 1;
                    // A zero counter means 256 on the 6502. It cannot fit
                    // in a 96-row pass, even at the top of a column.
                    if count == 0 || row + count > SCREEN_HEIGHT / 2 {
                        return Err(src);
                    }
                    count
                };
                for _ in 0..count {
                    page.write_byte(col, row * 2 + parity, byte & 0x7f);
                    row += 1;
                }
            }
        }
    }
    Ok(src)
}

/// Apply as many complete overlay commands as possible. Use [`try_delta_expand`]
/// when an incomplete overlay must leave the background untouched.
pub fn delta_expand(data: &[u8], page: &mut DhgrPage) -> usize {
    decode_delta(data, page).unwrap_or_else(|read| read)
}

/// Apply a complete delta, returning the byte count through its terminator.
/// Missing operands, invalid coordinates and unterminated streams return None.
pub fn try_delta_expand(data: &[u8], page: &mut DhgrPage) -> Option<usize> {
    let mut decoded = page.clone();
    let read = decode_delta(data, &mut decoded).ok()?;
    *page = decoded;
    Some(read)
}

fn decode_delta(data: &[u8], page: &mut DhgrPage) -> Result<usize, usize> {
    // DeltaExp and ExpClmSeq1 (UNPACK.S:286–357,442–468) advance down
    // consecutive rows, wrapping to the next column after row 191.
    let mut src = 0;
    let mut pos = 0;
    loop {
        let op = *data.get(src).ok_or(src)?;
        src += 1;
        let (value, count) = match op {
            0xff => return Ok(src),
            0x80 => {
                let coord = data.get(src..src + 2).ok_or(src)?;
                src += 2;
                let col = usize::from(coord[0]);
                let y = usize::from(coord[1]);
                if col == 0x80 {
                    return Ok(src);
                }
                if col >= DHGR_BYTES_PER_LINE || y >= SCREEN_HEIGHT {
                    return Err(src);
                }
                pos = col * SCREEN_HEIGHT + y;
                continue;
            }
            0x81..=0xfe => {
                let value = *data.get(src).ok_or(src)?;
                src += 1;
                (value, usize::from(op & 0x7f))
            }
            _ => (op, 1),
        };
        let end = pos + count;
        if end > DHGR_BYTES_PER_LINE * SCREEN_HEIGHT {
            return Err(src);
        }
        // The high bit of a repeated value skips the run, preserving pixels.
        if value & 0x80 == 0 {
            for i in pos..end {
                page.write_byte(i / SCREEN_HEIGHT, i % SCREEN_HEIGHT, value);
            }
        }
        pos = end;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sng_expand_unpacks_rle_into_hgr_page() {
        // Fill column 39 lines 191..0 with 192 bytes of 0x55 (becomes 0xD5 with bit 7 set)
        let data = [SNG_ESCAPE, 192, 0x55];
        let mut page = HgrPage::new();
        sng_expand(&data, &mut page);
        assert_eq!(page.read_byte(39, 191), 0xD5);
        assert_eq!(page.read_byte(39, 0), 0xD5);
        assert_eq!(page.read_byte(38, 191), 0x80);
    }

    #[test]
    fn a_truncated_single_hires_screen_is_not_a_complete_backdrop() {
        let data = [SNG_ESCAPE, 0, 0x21].repeat(30);
        assert_eq!(try_sng_expand(&data).unwrap().read_byte(0, 0), 0xa1);
        for missing in 1..=3 {
            assert!(try_sng_expand(&data[..data.len() - missing]).is_none());
        }
    }

    #[test]
    fn dbl_expand_and_delta_expand_write_dhgr_bytes() {
        // Crunch header (0) + col0 even (96x 0x2A) + col0 odd (96x 0x55)
        let data = [0u8, 0x80 | 0x2A, 96, 0x80 | 0x55, 96];
        let mut page = DhgrPage::new();
        dbl_expand(&data, &mut page);
        assert_eq!(page.read_byte(0, 0), 0x2A);
        assert_eq!(page.read_byte(0, 1), 0x55);
        assert_eq!(page.read_byte(0, 190), 0x2A);
        assert_eq!(page.read_byte(0, 191), 0x55);

        // Apply delta overlay at col=0, y=2 writing 0x7F twice
        let delta = [0x80, 0, 2, 0x82, 0x7F, 0xFF];
        delta_expand(&delta, &mut page);
        assert_eq!(page.read_byte(0, 2), 0x7F);
        assert_eq!(page.read_byte(0, 3), 0x7F);
    }

    #[test]
    fn complete_screen_interleaves_columns_and_leaves_sector_padding_unread() {
        let mut data = vec![0x41];
        for col in 0..80 {
            data.extend([col, 0x80 | col, 95, 0x80 | (col + 1), 96]);
        }
        let len = data.len();
        data.extend([0xff, 0xff]);
        let mut page = DhgrPage::new();
        assert_eq!(try_dbl_expand(&data, &mut page), Some(len));
        for col in 0..80 {
            for row in 0..192 {
                assert_eq!(page.read_byte(col, row), (col + row % 2) as u8);
            }
        }
    }

    #[test]
    fn bad_screen_cannot_replace_the_previous_page() {
        let mut page = DhgrPage::new();
        page.clear(17);
        let mut data = vec![0];
        for _ in 0..159 {
            data.extend([0x8a, 96]);
        }
        for last in [&[][..], &[0x8b], &[0x8b, 0], &[0x8b, 97], &[1, 0x8b, 96]] {
            data.truncate(1 + 159 * 2);
            data.extend(last);
            assert_eq!(try_dbl_expand(&data, &mut page), None);
            assert!(page.aux.iter().chain(&page.main).all(|&byte| byte == 17));
        }
    }

    #[test]
    fn delta_skips_across_columns_and_accepts_both_terminators() {
        let mut page = DhgrPage::new();
        page.clear(17);
        let data = [
            0x80, 0, 190, 5, 0x82, 0xff, 0x82, 6, 0x80, 79, 191, 7, 0xff, 8,
        ];
        assert_eq!(try_delta_expand(&data, &mut page), Some(13));
        assert_eq!(page.read_byte(0, 190), 5);
        assert_eq!(page.read_byte(0, 191), 17);
        assert_eq!(page.read_byte(1, 0), 17);
        assert_eq!(page.read_byte(1, 1), 6);
        assert_eq!(page.read_byte(1, 2), 6);
        assert_eq!(page.read_byte(79, 191), 7);
        let data = [0x80, 0, 0, 9, 0x80, 0x80, 0, 10];
        assert_eq!(try_delta_expand(&data, &mut page), Some(7));
        assert_eq!(page.read_byte(0, 0), 9);
        assert_eq!(page.read_byte(0, 1), 17);
    }

    #[test]
    fn invalid_delta_does_not_leave_a_partial_overlay() {
        let mut page = DhgrPage::new();
        for tail in [
            &[][..],
            &[0x80, 1],
            &[0x81],
            &[0x80, 80, 0, 0xff],
            &[0x80, 0, 192, 0xff],
            &[0x80, 79, 191, 0x82, 1, 0xff],
        ] {
            let mut data = vec![0x80, 2, 4, 7];
            data.extend(tail);
            assert_eq!(try_delta_expand(&data, &mut page), None);
            assert_eq!(page.read_byte(2, 4), 0);
        }
    }
}
