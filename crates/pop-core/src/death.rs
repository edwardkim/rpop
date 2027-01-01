//! Death, final time-out and retry prompt (TOPCTRL.S CtrlPlayer).

use crate::audio::{AudioQueue, SoundId};
use crate::combat::GuardState;
use crate::physics::{KidState, SCRN_BOTTOM};

const DEAD_ENOUGH: u8 = 4;
const CONT_FLASH: u8 = 95;
const CONT_OFF: u8 = 15;

#[derive(Default)]
pub(crate) struct DeathState {
    still_ticks: u8,
    message_timer: u8,
}

pub(crate) enum DeathAction {
    Wait,
    TimeUp,
    Restart,
    Attract,
}

/// TOPCTRL.S:644–661 checks Cold? before AnimChar. Kill0 treats a fall
/// off the bottom of the level as pose 185 even without a landing.
pub(crate) fn settled(kid: &KidState) -> bool {
    !kid.alive && (matches!(kid.posn, 177 | 178 | 185) || kid.y > SCRN_BOTTOM)
}

/// TOPCTRL.S:1200–1212 gives the Shadow priority over an armed death.
fn song(kid: &KidState, guard: &GuardState) -> SoundId {
    if guard.active && guard.char_id == 1 {
        SoundId::ShadowDeathMusic
    } else if kid.heroic {
        SoundId::HeroicDeathMusic
    } else {
        SoundId::DeathTune
    }
}

impl DeathState {
    /// TOPCTRL.S:1495–1524. Display uses the timer *after* DispMsg decrements it.
    pub(crate) fn visible(&self) -> bool {
        let left = self.message_timer;
        left >= CONT_FLASH || (left >= CONT_OFF && left & 7 < 3)
    }

    /// Called only if CtrlPlayer saw a settled death at frame entry.
    pub(crate) fn tick(
        &mut self,
        kid: &KidState,
        guard: &GuardState,
        time_up: bool,
        button: bool,
        audio: &mut AudioQueue,
    ) -> DeathAction {
        if self.still_ticks == 0 {
            audio.cue_song(song(kid, guard), u8::MAX);
        }
        if self.still_ticks < DEAD_ENOUGH {
            self.still_ticks += 1;
        } else if !audio.song_pending() {
            if time_up {
                return DeathAction::TimeUp;
            }
            // CtrlPlayer checks expiry before reading the current button
            // state, even during the dark part of the blink cycle.
            if self.message_timer == 1 {
                return DeathAction::Attract;
            }
            if button {
                return DeathAction::Restart;
            }
            if self.message_timer == 0 {
                self.message_timer = u8::MAX;
            }
            self.message_timer -= 1;
            if (CONT_OFF..CONT_FLASH).contains(&self.message_timer) && self.message_timer & 7 == 2 {
                audio.push(SoundId::FlashMsg);
            }
        }

        DeathAction::Wait
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pending_shadow_cue_has_255_attempts_and_cannot_block_continue_forever() {
        let mut kid = KidState::default();
        kid.posn = 185;
        kid.alive = false;
        kid.heroic = true;
        let mut guard = GuardState::default();
        let mut audio = AudioQueue::new();

        for blocked in [254, 255] {
            let mut state = DeathState::default();
            guard.active = true;
            guard.char_id = 1;
            for _ in 0..blocked {
                assert!(matches!(
                    state.tick(&kid, &guard, false, false, &mut audio),
                    DeathAction::Wait
                ));
                assert_eq!(audio.poll_song(false), None);
                assert!(!state.visible());
            }
            // The choice is latched at death even if the Shadow has vanished.
            guard.active = false;
            state.tick(&kid, &guard, false, false, &mut audio);
            assert_eq!(
                audio.poll_song(true),
                (blocked == 254).then_some(SoundId::ShadowDeathMusic)
            );
            assert!(!state.visible());
            state.tick(&kid, &guard, false, false, &mut audio);
            assert!(state.visible());
        }
    }
}
