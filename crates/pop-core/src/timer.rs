//! SPECIALK.S GETMINLEFT and KEEPTIME, in gameplay frames.

pub const MINUTE_TICKS: u32 = 725;
const SECOND_TICKS: u32 = MINUTE_TICKS / 60;
pub(crate) const HOUR_TICKS: u32 = 60 * MINUTE_TICKS;
const TIMEOUT_DELAY: u32 = 5;
/// The timeout request comes five frames after the 60-minute mark.
pub const INITIAL_TIMER_TICKS: u32 = HOUR_TICKS + TIMEOUT_DELAY;

/// TOPCTRL.S leveltimer and SUBS.S timemsgtimer.
pub const BANNER_TICKS: u16 = 20;
pub const VIZIER_BANNER_TICKS: u16 = BANNER_TICKS + 5;

const MINUTE: u16 = MINUTE_TICKS as u16;
/// SPECIALK.S:1233–1253. NextTimeMsg is a byte offset into these words.
const TIMETABLE: [u16; 18] = [
    0,
    5 * MINUTE,
    10 * MINUTE,
    15 * MINUTE,
    20 * MINUTE,
    25 * MINUTE,
    30 * MINUTE,
    35 * MINUTE,
    40 * MINUTE,
    45 * MINUTE,
    50 * MINUTE,
    55 * MINUTE,
    56 * MINUTE,
    57 * MINUTE,
    58 * MINUTE,
    59 * MINUTE + 1,
    INITIAL_TIMER_TICKS as u16,
    u16::MAX,
];

/// GETMINLEFT tests the boundary before subtracting from its BCD counter.
/// A full minute therefore changes on the frame *after* a multiple of 725.
/// Before the last minute only the minute digits exist on Apple II. Interpolate
/// the browser's seconds within that minute, preserving the same HUD rounding.
pub const fn remaining_seconds(ticks: u32) -> u32 {
    let elapsed = INITIAL_TIMER_TICKS.saturating_sub(ticks);
    if elapsed == 0 {
        return 3600;
    }
    let final_minute = 59 * MINUTE_TICKS;
    if elapsed <= final_minute {
        (HOUR_TICKS - elapsed) * 60 / MINUTE_TICKS + 1
    } else {
        61u32.saturating_sub((elapsed - final_minute).div_ceil(SECOND_TICKS))
    }
}

/// Convert the old 720-frame minutes, rounding to the nearest game frame.
/// Zero is already expired, including the last chance on level 13.
pub fn legacy_ticks(old: u32) -> u32 {
    const LEGACY_MINUTE: u32 = 720;
    if old == 0 {
        return 0;
    }
    let old = old.min(60 * LEGACY_MINUTE);
    (old * MINUTE_TICKS + LEGACY_MINUTE / 2) / LEGACY_MINUTE + TIMEOUT_DELAY
}

/// Older saves did not record NextTimeMsg. Skip elapsed announcements, but
/// keep the opening request when no frame of the new game has elapsed.
pub fn next_message(ticks: u32) -> u8 {
    let elapsed = INITIAL_TIMER_TICKS.saturating_sub(ticks);
    if elapsed == 0 {
        return 0;
    }
    let passed = TIMETABLE.partition_point(|&at| u32::from(at) <= elapsed);
    (passed * 2) as u8
}

/// One word past the last entry means all requests have been issued.
pub const fn valid_message(next: u8) -> bool {
    next & 1 == 0 && next as usize <= TIMETABLE.len() * 2
}

/// KEEPTIME checks the high and low bytes independently, even after the high
/// byte has passed its target. Busy banners defer the request without consuming it.
pub fn request_due(elapsed: u16, next: &mut u8, busy: bool) -> bool {
    if busy || !valid_message(*next) {
        return false;
    }
    let Some(&target) = TIMETABLE.get(usize::from(*next / 2)) else {
        return false;
    };
    let [lo, hi] = elapsed.to_le_bytes();
    let [target_lo, target_hi] = target.to_le_bytes();
    if hi < target_hi || lo < target_lo {
        return false;
    }
    *next += 2;
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn minutes_change_just_after_each_725_frame_boundary() {
        assert_eq!(INITIAL_TIMER_TICKS, 43_505);
        assert_eq!(remaining_seconds(INITIAL_TIMER_TICKS), 3600);
        for elapsed in 1..=42_775 {
            let seconds = remaining_seconds(INITIAL_TIMER_TICKS - elapsed);
            assert_eq!(seconds.div_ceil(60), 61 - elapsed.div_ceil(725));
        }
    }

    #[test]
    fn final_minute_counts_twelve_frames_per_second() {
        for (elapsed, seconds) in [
            (42_775, 61),
            (42_776, 60),
            (42_787, 60),
            (42_788, 59),
            (43_483, 2),
            (43_484, 1),
            (43_495, 1),
            (43_496, 0),
            (43_505, 0),
        ] {
            assert_eq!(remaining_seconds(INITIAL_TIMER_TICKS - elapsed), seconds);
        }
    }

    #[test]
    fn requests_progress_through_timeout_and_the_saturated_frame_counter_once() {
        let mut next = 0;
        let mut requests = Vec::new();
        for elapsed in 1..=u16::MAX {
            // FirstFrame already drew the level banner once before MainLoop.
            if request_due(elapsed, &mut next, elapsed < BANNER_TICKS) {
                requests.push(elapsed);
            }
        }
        assert_eq!(
            requests,
            [
                20, 3625, 7250, 10875, 14500, 18125, 21750, 25375, 29000, 32625, 36250, 39875,
                40600, 41325, 42050, 42776, 43505, 65535,
            ]
        );
        assert_eq!(next, 36);
        assert!(valid_message(next));
        assert!(!request_due(u16::MAX, &mut next, false));
        assert_eq!(next, 36);
    }

    #[test]
    fn delayed_request_still_checks_the_low_byte_and_advances_only_one_word() {
        let mut next = 2; // 5 * 725 = 0x0e29
        assert!(!request_due(0x0e29, &mut next, true));
        assert!(!request_due(0x0f28, &mut next, false));
        assert_eq!(next, 2);
        assert!(request_due(0x0f29, &mut next, false));
        assert_eq!(next, 4);
        for mut invalid in [1, 33, 38, 255] {
            assert!(!valid_message(invalid));
            assert!(!request_due(u16::MAX, &mut invalid, false));
        }
    }

    #[test]
    fn legacy_save_rescales_minutes_and_infers_only_future_messages() {
        assert_eq!(legacy_ticks(u32::MAX), 43_505);
        assert_eq!(legacy_ticks(72), 78); // 72.5 frames rounds up, then +5
        for (old, ticks, next) in [
            (43_200, 43_505, 0),
            (43_199, 43_504, 2),
            (39_600, 39_880, 4),
            (720, 730, 30),
            (719, 729, 32),
            (1, 6, 32),
            (0, 0, 34),
        ] {
            assert_eq!(legacy_ticks(old), ticks);
            assert_eq!(next_message(ticks), next);
        }
    }
}
