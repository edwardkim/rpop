//! Recorded input playback for the attract-mode demo and Level 5 Shadow
//! (`DemoProg1` in `SUBS.S:1194-1222`, `ShadProg5` in `AUTO.S:1130-1138`).

use crate::game::character::Direction;
use crate::input::InputState;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[repr(i8)]
pub enum DemoCmd {
    EndProg = -2,
    EndDemo = -1,
    #[default]
    Ctr = 0,
    Fwd = 1,
    Back = 2,
    Up = 3,
    Down = 4,
    UpFwd = 5,
    Press = 6,
    Release = 7,
}

/// Exact prerecorded command list `DemoProg1` from `SUBS.S` lines 1194-1222.
/// Format: `(frame_number, command)`.
pub const DEMO_PROG_1: &[(u8, DemoCmd)] = &[
    (0, DemoCmd::Ctr),
    (1, DemoCmd::Fwd),
    (13, DemoCmd::Ctr),
    (30, DemoCmd::Fwd),   // start running...
    (37, DemoCmd::UpFwd), // jump 1st pit
    (47, DemoCmd::Ctr),
    (48, DemoCmd::Fwd),  // & keep running
    (65, DemoCmd::Ctr),  // stop (d1 = 65)
    (73, DemoCmd::Back), // look back...
    (75, DemoCmd::Ctr),
    (99, DemoCmd::Back),
    (100, DemoCmd::Ctr),
    (115, DemoCmd::UpFwd), // jump 2nd pit (d2 = 115)
    (128, DemoCmd::Press), // & grab ledge
    (136, DemoCmd::Up),
    (157, DemoCmd::Release),
    (158, DemoCmd::Ctr),
    (159, DemoCmd::Fwd),
    (173, DemoCmd::Down),
    (177, DemoCmd::Ctr),
    (178, DemoCmd::Fwd),
    (188, DemoCmd::Ctr),
    (193, DemoCmd::Fwd), // d3 = 193
    (205, DemoCmd::Ctr),
    (233, DemoCmd::EndDemo),
];

/// Exact Level 5 Thief command list `ShadProg5` from `AUTO.S` lines 1130-1138.
pub const SHAD_PROG_5: &[(u8, DemoCmd)] = &[
    (0, DemoCmd::Ctr),
    (1, DemoCmd::Fwd),
    (14, DemoCmd::Ctr),
    (18, DemoCmd::Press),
    (29, DemoCmd::Release),
    (45, DemoCmd::Back),
    (49, DemoCmd::Fwd),
    (255, DemoCmd::EndProg),
];

/// Stateful `AUTOPLAYBACK` player (`AUTO.S:1149-1215`).
#[derive(Debug, Clone, Default)]
pub struct DemoPlayback {
    pub active: bool,
    pub frame: u8,
    pub cursor: usize,
    pub last_cmd: DemoCmd,
    pub action_held: bool,
    pub ended: bool,
    // Relative joystick axes set independently by DoFwd, DoUp, etc. in AUTO.S.
    horizontal: i8,
    vertical: i8,
}

impl DemoPlayback {
    pub fn start(&mut self) {
        *self = Self {
            active: true,
            ..Self::default()
        };
    }

    pub fn stop(&mut self) {
        self.active = false;
        self.action_held = false;
    }

    /// Advances `DEMO_PROG_1` by one tick and converts the command to an `InputState`
    /// relative to Kid's current facing direction.
    pub fn next_input(&mut self, face: Direction) -> InputState {
        self.next_program_input(DEMO_PROG_1, face)
    }

    pub(crate) fn next_shadow_input(&mut self, face: Direction) -> InputState {
        // AUTOCTRL runs DoRelease before ShadowProg every tick (AUTO.S:160–161).
        self.horizontal = 0;
        self.vertical = 0;
        self.action_held = false;
        self.next_program_input(SHAD_PROG_5, face)
    }

    fn next_program_input(&mut self, program: &[(u8, DemoCmd)], face: Direction) -> InputState {
        if !self.active || self.frame >= 254 {
            return InputState::default();
        }
        self.frame += 1;
        // AUTOPLAYBACK consumes at most one command per tick, including the initial Ctr.
        if self.cursor < program.len() && self.frame >= program[self.cursor].0 {
            self.last_cmd = program[self.cursor].1;
            self.cursor += 1;
        }

        let fwd = match face {
            Direction::Right => InputState::RIGHT,
            Direction::Left => InputState::LEFT,
        };
        let back = match face {
            Direction::Right => InputState::LEFT,
            Direction::Left => InputState::RIGHT,
        };

        match self.last_cmd {
            DemoCmd::Ctr | DemoCmd::EndDemo | DemoCmd::EndProg => {
                self.ended = self.last_cmd != DemoCmd::Ctr;
                self.horizontal = 0;
                self.vertical = 0;
                self.action_held = false;
            }
            DemoCmd::Fwd => self.horizontal = -1,
            DemoCmd::Back => self.horizontal = 1,
            DemoCmd::Up => self.vertical = -1,
            DemoCmd::Down => self.vertical = 1,
            DemoCmd::UpFwd => {
                self.vertical = -1;
                self.horizontal = -1;
            }
            DemoCmd::Press => self.action_held = true,
            DemoCmd::Release => self.action_held = false,
        }
        let mut bits = match self.horizontal {
            -1 => fwd,
            1 => back,
            _ => 0,
        };
        bits |= match self.vertical {
            -1 => InputState::UP,
            1 => InputState::DOWN,
            _ => 0,
        };
        if self.action_held {
            bits |= InputState::ACTION;
        }
        InputState::from_bits(bits)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shadow_repeats_each_command_with_fresh_controls_until_the_frame_limit() {
        let mut playback = DemoPlayback::default();
        playback.start();
        for frame in 1..=255 {
            let expected = match frame {
                2..=13 | 49..=254 => InputState::RIGHT,
                18..=28 => InputState::ACTION,
                45..=48 => InputState::LEFT,
                _ => 0,
            };
            let input = playback.next_shadow_input(Direction::Right);
            assert_eq!(input.bits(), expected, "playback tick {frame}");
        }
        assert_eq!(playback.frame, 254);
    }

    #[test]
    fn playback_centers_after_a_turn_and_rolls_without_releasing_forward() {
        let mut demo = DemoPlayback::default();
        demo.start();
        for frame in 1..=177 {
            let input = demo.next_input(Direction::Left);
            match frame {
                1 | 75 | 100 | 158 | 177 => assert_eq!(input.bits(), 0),
                2 | 159 => assert_eq!(input.bits(), InputState::LEFT),
                73 | 74 | 99 => assert_eq!(input.bits(), InputState::RIGHT),
                128..=156 => assert!(input.action()),
                157 => assert!(!input.action()),
                173..=176 => assert_eq!(input.bits(), InputState::LEFT | InputState::DOWN),
                _ => {}
            }
        }
        demo.start();
        assert_eq!(demo.next_input(Direction::Right).bits(), 0);
        assert!(demo.next_input(Direction::Right).right());
    }
}
