//! Apple II HGR HUD Strength Meters (`DRAWKIDMETER`/`DRAWOPPMETER`), Message Boxes
//! (`PRINTLEVEL`, `TIMELEFTMSG`, `CONTINUEMSG`), and Princess's Room cutscene animations
//! (`PSETUPFLAME`, `TWINKLE`, `DRAWGLASS`, `FLOW`, `DRAWPOST`) faithfully ported from `GAMEBG.S`.

use crate::render::lists::DrawLists;
use crate::video::{BlitParams, ClipRect, HgrPage, HiresOp, ImageTable, lay};

// Strength meter coordinates (`GAMEBG.S` lines 93-101)
const KID_STR_X: [i16; 12] = [0, 1, 2, 3, 4, 5, 6, 8, 9, 10, 11, 12];
const KID_STR_OFF: [u8; 12] = [0, 1, 2, 3, 4, 5, 6, 0, 1, 2, 3, 4];

const OPP_STR_X: [i16; 12] = [39, 38, 37, 36, 35, 34, 32, 31, 30, 29, 28, 27];
const OPP_STR_OFF: [u8; 12] = [5, 4, 3, 2, 1, 0, 6, 5, 4, 3, 2, 1];

// Coded background IDs in `IMG.BGTAB2.*` (`bit 7` set -> `id & 0x7F` = 8..12)
const BULLET_ID: u8 = 0x08;
const BLINE_IDS: [u8; 3] = [0x09, 0x0A, 0x0B];
const BLANK_ID: u8 = 0x0C;

// Message box & digit sprite IDs in `IMG.BGTAB1.*` (`GAMEBG.S` lines 161-180)
const MY: i16 = 90;
const LOW_MY: i16 = 153;
const HI_CONT_Y: i16 = 73;
const LOW_CONT_Y: i16 = 168;

const IMG_LEVEL_MSG: u8 = 0x7A;
const IMG_MSG_BOX: u8 = 0x7B;
const IMG_CONT_BOX: u8 = 0x7C;
const IMG_TIME_LEFT: u8 = 0x7D;
const IMG_SECONDS: u8 = 0x7F;
const DIGIT_IDS: [u8; 10] = [0x70, 0x71, 0x72, 0x73, 0x74, 0x75, 0x76, 0x77, 0x78, 0x79];

// Princess's room cutscene sprites in `IMG.CHTAB6.A/B` (`GAMEBG.S` lines 106-150, `SUBS.S:306-309`)
const POST_X: i16 = 31;
const POST_Y: i16 = 152;
const POST_IMG: u8 = 0x0C;

const STAR_X: i16 = 2;
const STAR_Y: [i16; 4] = [0x62, 0x65, 0x6D, 0x72];
const STAR_IMG: [u8; 4] = [0x2A, 0x2B, 0x2B, 0x2A];

const GLASS_X: i16 = 19;
const GLASS_Y: i16 = 151;
const GLASS_IMG: [u8; 9] = [0x15, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12, 0x13, 0x14];
const SAND_HT: [i16; 9] = [0, 1, 2, 3, 4, 5, 6, 7, 7];
const FLOW_IMG: [u8; 3] = [0x16, 0x17, 0x18];
const PTORCH_FLAME: [u8; 18] = [1, 2, 3, 4, 5, 6, 7, 8, 9, 3, 5, 7, 1, 4, 9, 2, 8, 6];

/// Maps remaining seconds to Apple II `getglass` discrete hourglass fill states (`SUBS.S:1276-1293`):
/// - `< 6 min` -> `7`
/// - `< 11 min` -> `6`
/// - `< 21 min` -> `5`
/// - `< 41 min` -> `4`
/// - `>= 41 min` -> `3`
pub fn get_glass_state(remaining_seconds: u32) -> usize {
    if remaining_seconds == 0 {
        return 8;
    }
    let mins = remaining_seconds.div_ceil(60);
    if mins < 6 {
        7
    } else if mins < 11 {
        6
    } else if mins < 21 {
        5
    } else if mins < 41 {
        4
    } else {
        3
    }
}

/// Draws Kid's strength meter (lower-left) and active Opponent's strength meter (lower-right)
/// directly onto the HGR screen at `y = 191`, faithfully matching `GAMEBG.S:508-638`
/// (always reserving the final 1 HP for `BULLET_ID`).
pub fn draw_strength_meters(
    page: &mut HgrPage,
    bg2: &ImageTable,
    kid_hp: u8,
    kid_max_hp: u8,
    opp_hp: u8,
    tick_count: u64,
    _lists: &DrawLists,
) {
    // GAMEBG.S:508–571, 605–659. Kid blanks extend to max HP. The opponent
    // only needs a blank when its last point is hidden on the blinking page.
    for (hp, limit, x, offset, mirror) in [
        (kid_hp, kid_max_hp, &KID_STR_X, &KID_STR_OFF, false),
        (opp_hp, opp_hp, &OPP_STR_X, &OPP_STR_OFF, true),
    ] {
        let visible = if hp == 1 && tick_count & 1 != 0 {
            0
        } else {
            usize::from(hp).min(x.len())
        };

        let mut drawn = 0;
        while drawn < visible {
            // Reserve the final point for the single bullet sprite.
            let remaining = visible - drawn;
            let (image, count) = if remaining == 1 {
                (BULLET_ID, 1)
            } else {
                let count = (remaining - 1).min(BLINE_IDS.len());
                (BLINE_IDS[count - 1], count)
            };
            if let Some(sp) = bg2.get(image) {
                let p = BlitParams::new(x[drawn], 191, offset[drawn], HiresOp::Sta);
                lay(page, sp, p.mirrored(mirror));
            }
            drawn += count;
        }

        if let Some(blank) = bg2.get(BLANK_ID) {
            for i in drawn..usize::from(limit).min(x.len()) {
                let p = BlitParams::new(x[i], 191, offset[i], HiresOp::And);
                lay(page, blank, p.mirrored(mirror));
            }
        }
    }
}

/// `PRINTLEVEL` (`GAMEBG.S` lines 275-328): superimposes the authentic Apple II `"LEVEL XX"` banner.
pub fn draw_level_banner(page: &mut HgrPage, bg1: &ImageTable, level_num: u8) {
    let display_lvl = level_num.min(12);
    if let Some(box_sp) = bg1.get(IMG_MSG_BOX) {
        lay(page, box_sp, BlitParams::new(15, MY, 0, HiresOp::Sta));
    }
    let off = if display_lvl >= 10 { 0 } else { 3 };
    if let Some(lbl_sp) = bg1.get(IMG_LEVEL_MSG) {
        lay(page, lbl_sp, BlitParams::new(16, MY - 5, off, HiresOp::Ora));
    }

    let mut x = 22i16;
    if display_lvl >= 10 {
        if let Some(d1) = bg1.get(DIGIT_IDS[1]) {
            lay(page, d1, BlitParams::new(x, MY - 5, off, HiresOp::Ora));
        }
        x += 1;
    }
    if let Some(d2) = bg1.get(DIGIT_IDS[usize::from(display_lvl % 10)]) {
        lay(page, d2, BlitParams::new(x, MY - 5, off, HiresOp::Ora));
    }
}

/// `TIMELEFTMSG` (`GAMEBG.S` lines 187-269): superimposes `"XX MINUTES LEFT"` or `"XX SECONDS LEFT"`.
pub fn draw_time_left_banner(
    page: &mut HgrPage,
    bg1: &ImageTable,
    remaining_seconds: u32,
    low_pos: bool,
) {
    let y = if low_pos { LOW_MY } else { MY };
    if let Some(box_sp) = bg1.get(IMG_TIME_LEFT) {
        lay(page, box_sp, BlitParams::new(11, y, 0, HiresOp::Sta));
    }

    let mins = remaining_seconds.div_ceil(60).min(99);
    let show_secs = mins < 2;
    let val = if show_secs {
        remaining_seconds.min(99)
    } else {
        mins
    };

    let tens = (val / 10) as usize;
    let ones = (val % 10) as usize;

    if tens > 0
        && let Some(d1) = bg1.get(DIGIT_IDS[tens])
    {
        lay(page, d1, BlitParams::new(12, y - 5, 0, HiresOp::Ora));
    }
    if let Some(d2) = bg1.get(DIGIT_IDS[ones]) {
        lay(page, d2, BlitParams::new(13, y - 5, 0, HiresOp::Ora));
    }

    if show_secs && let Some(sec_sp) = bg1.get(IMG_SECONDS) {
        lay(page, sec_sp, BlitParams::new(14, y - 5, 0, HiresOp::Sta));
    }
}

/// `CONTINUEMSG` (`GAMEBG.S` lines 333-343): superimposes `"PRESS BUTTON TO CONTINUE"`.
pub fn draw_continue_banner(page: &mut HgrPage, bg1: &ImageTable, low_pos: bool) {
    let y = if low_pos { LOW_CONT_Y } else { HI_CONT_Y };
    if let Some(sp) = bg1.get(IMG_CONT_BOX) {
        lay(page, sp, BlitParams::new(13, y, 0, HiresOp::Sta));
    }
}

/// Animates the Princess's Room cutscene elements (`PAC.PROOM` backdrop + `IMG.CHTAB6.A/B`
/// torches, twinkling stars, hourglass, clipped sand stream, and `ORA` bedpost) from `GAMEBG.S`.
#[allow(clippy::too_many_arguments)]
pub fn draw_princess_room_overlays(
    page: &mut HgrPage,
    ch6: &ImageTable,
    glass_state: usize,
    tick_count: u64,
    torch_steps: u64,
    show_hourglass: bool,
    sand_flowing: bool,
    post_only: bool,
) {
    if post_only {
        // `DRAWPOST` (`GAMEBG.S:819-829`): ORA bedpost over foreground characters
        if let Some(sp) = ch6.get(POST_IMG) {
            lay(page, sp, BlitParams::new(POST_X, POST_Y, 0, HiresOp::Ora));
        }
        return;
    }

    // 1. Animated torches at exact Apple II coords (`SUBS.S:306-309`: x=13/0, x=25/6, y=113)
    // PBURN starts at the right torch and alternates. PlaySong calls it
    // once per pass, whereas DoFast calls it twice.
    let f1 = PTORCH_FLAME[(torch_steps / 2) as usize % PTORCH_FLAME.len()];
    let f2 = PTORCH_FLAME[(torch_steps.div_ceil(2) as usize + 7) % PTORCH_FLAME.len()];
    if let Some(sp) = ch6.get(f1) {
        lay(page, sp, BlitParams::new(13, 113, 0, HiresOp::Sta));
    }
    if let Some(sp) = ch6.get(f2) {
        lay(page, sp, BlitParams::new(25, 113, 6, HiresOp::Sta));
    }

    // 2. Twinkling stars outside the palace window (`TWINKLE`, `GAMEBG.S:794-812` uses `Eor`)
    for (i, (&sy, &img_id)) in STAR_Y.iter().zip(STAR_IMG.iter()).enumerate() {
        let phase = (tick_count.wrapping_mul(5).wrapping_add(i as u64 * 17)) % 13;
        if phase < 2
            && let Some(sp) = ch6.get(img_id)
        {
            lay(page, sp, BlitParams::new(STAR_X, sy, 0, HiresOp::Eor));
        }
    }

    // 3. Hourglass & `BOTCUT`-clipped falling sand (`DRAWGLASS` + `FLOW`, `GAMEBG.S:918-937`)
    if show_hourglass {
        let gs = glass_state.min(GLASS_IMG.len() - 1);
        if let Some(sp) = ch6.get(GLASS_IMG[gs]) {
            lay(page, sp, BlitParams::new(GLASS_X, GLASS_Y, 0, HiresOp::Sta));
        }
        if sand_flowing && gs < 8 {
            let flow_id = FLOW_IMG[(tick_count as usize) % FLOW_IMG.len()];
            if let Some(sp) = ch6.get(flow_id) {
                let bot_cut = GLASS_Y - SAND_HT[gs];
                let mut params = BlitParams::new(GLASS_X + 1, GLASS_Y - 2, 0, HiresOp::Sta);
                params.clip = ClipRect {
                    left: 0,
                    right: 40,
                    top: 0,
                    bottom: bot_cut,
                };
                lay(page, sp, params);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_hp_blinks_with_blank_masks_on_both_sides_of_the_screen() {
        // A one-byte solid segment and an asymmetrical blank to check mirroring and AND.
        let mut bytes = vec![BLANK_ID];
        let base = 0x6000 + 1 + 2 * u16::from(BLANK_ID);
        for id in 1..=BLANK_ID {
            let offset = if id == BLANK_ID { 3 } else { 0 };
            bytes.extend((base + offset).to_le_bytes());
        }
        bytes.extend([1, 1, 0xff, 1, 1, 0x81]);
        let images = ImageTable::from_bytes(&bytes).unwrap();
        let mut page = HgrPage::new();
        let lists = DrawLists::new();

        for (tick, hp, background, expected) in [
            (1, 1, 0xfe, [0x80, 0x9e, 0xf0]),
            (2, 1, 0x80, [0xff, 0xe0, 0x9f]),
            (3, 2, 0x80, [0xff, 0xef, 0x9f]),
            // At zero HP only the Kid's unused slots are blanked.
            (4, 0, 0xfe, [0x80, 0xfe, 0xfe]),
        ] {
            page.clear(background);
            draw_strength_meters(&mut page, &images, hp, 3, hp, tick, &lists);
            let edge_bytes = [0, 38, 39].map(|x| page.read_byte(x, 191));
            assert_eq!(edge_bytes, expected, "HP {hp}, tick {tick}");
        }
    }
}
