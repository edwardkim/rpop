//! MISC.S DOSAVEGAME stores the starting strength, elapsed frames and next
//! time message. The level 3 milestone belongs only to the current run.

use crate::timer;

pub(crate) struct Save {
    pub level: u8,
    pub strength: u8,
    pub elapsed: u16,
    pub next_message: u8,
}

impl Save {
    pub fn encode(&self) -> String {
        format!(
            "v2,{},{},{},{}",
            self.level, self.strength, self.elapsed, self.next_message
        )
    }

    pub fn decode(data: &str) -> Option<Self> {
        let parts: Vec<_> = data.trim().split(',').collect();
        match parts.as_slice() {
            ["v2", level, strength, elapsed, next] => {
                let save = Self {
                    level: level.parse().ok()?,
                    strength: strength.parse().ok()?,
                    elapsed: elapsed.parse().ok()?,
                    next_message: next.parse().ok()?,
                };
                ((3..=14).contains(&save.level)
                    && (3..=10).contains(&save.strength)
                    && timer::valid_message(save.next_message))
                .then_some(save)
            }
            // Legacy browser saves used 720 ticks per minute and stored
            // a checkpoint flag in place of the next time announcement.
            [level, strength, remaining, milestone] => {
                let level = level.parse().ok()?;
                let strength = strength.parse::<u8>().ok()?.clamp(3, 10);
                let ticks = timer::legacy_ticks(remaining.parse().ok()?);
                milestone.parse::<u8>().ok()?;
                (1..=14).contains(&level).then_some(Self {
                    level,
                    strength,
                    elapsed: (timer::INITIAL_TIMER_TICKS - ticks) as u16,
                    next_message: timer::next_message(ticks),
                })
            }
            _ => None,
        }
    }
}
