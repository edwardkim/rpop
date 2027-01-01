//! Input state mapped from Apple II keyboard / joystick controls (`CTRL.S`, `SPECIALK.S`).

/// Bitmask representation of player inputs passed from the host (browser or native).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct InputState(u16);

/// GRAFIX.S SETCENTER, JREAD and GETSELECT. The host submits paddle
/// counters separately from keyboard events so motion cannot press a key.
#[derive(Debug, Clone, Default)]
pub struct Joystick {
    center: Option<[u8; 2]>,
    axes: [u8; 2],
    reverse: [bool; 2],
}

impl Joystick {
    /// Ctrl+J resets both reversals, including on an unsuccessful probe.
    /// PREAD sets the high bit when a paddle has timed out.
    pub fn calibrate(&mut self, x: u8, y: u8) -> bool {
        self.reverse = [false; 2];
        self.axes = [x, y];
        self.center = ((x | y) < 128).then_some(self.axes);
        self.center.is_some()
    }

    pub fn select_keyboard(&mut self) {
        self.center = None;
    }

    pub fn set_axes(&mut self, x: u8, y: u8) {
        self.axes = [x, y];
    }

    pub fn flip_x(&mut self) -> bool {
        self.reverse[0] = !self.reverse[0];
        self.reverse[0]
    }

    pub fn flip_y(&mut self) -> bool {
        self.reverse[1] = !self.reverse[1];
        self.reverse[1]
    }

    pub(crate) fn controls(&self, keyboard: InputState) -> InputState {
        let Some(center) = self.center else {
            return keyboard;
        };
        // GRAFIX.S:177–178,1173–1192. Keep the lower edge neutral and
        // include the upper edge. Signed deltas also allow centering near
        // a browser axis limit without an unsigned threshold wrapping.
        let direction = |i: usize, width: i16, negative: u16, positive: u16| {
            let delta = i16::from(self.axes[i]) - i16::from(center[i]);
            if (-width..width).contains(&delta) {
                0
            } else if (delta < 0) ^ self.reverse[i] {
                negative
            } else {
                positive
            }
        };
        InputState(
            (keyboard.0 & !InputState::DIRECTIONS)
                | direction(0, 10, InputState::LEFT, InputState::RIGHT)
                | direction(1, 15, InputState::UP, InputState::DOWN),
        )
    }
}

/// The keyboard strobe is independent of the current action button.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum KeyPress {
    Escape,
    Restart,
    ShowTime,
    Other,
}

impl InputState {
    pub const LEFT: u16 = 1 << 0;
    pub const RIGHT: u16 = 1 << 1;
    pub const UP: u16 = 1 << 2;
    pub const DOWN: u16 = 1 << 3;
    pub const ACTION: u16 = 1 << 4; // Shift / careful step / grab ledge / drink / sword strike
    pub const RESTART: u16 = 1 << 5; // Ctrl-A / R
    pub const PAUSE: u16 = 1 << 6; // Esc (freeze + single-frame step)
    pub const SHOW_TIME: u16 = 1 << 7; // Space (show remaining time without pausing)
    /// One fresh keyboard event, including unmapped keys and consecutive taps.
    /// Combine with PAUSE, RESTART or SHOW_TIME to identify a command.
    pub const KEY_PRESS: u16 = 1 << 8;
    const DIRECTIONS: u16 = Self::LEFT | Self::RIGHT | Self::UP | Self::DOWN;

    pub(crate) fn take_keypress(&mut self, previous: Self) -> Option<KeyPress> {
        // Hosts that only send held masks still generate presses on rising edges.
        let fresh = if self.contains(Self::KEY_PRESS) {
            let bits = self.0;
            self.0 &= !Self::KEY_PRESS;
            bits
        } else {
            self.0 & !previous.0
        };
        if fresh & Self::PAUSE != 0 {
            Some(KeyPress::Escape)
        } else if fresh & Self::RESTART != 0 {
            Some(KeyPress::Restart)
        } else if fresh & Self::SHOW_TIME != 0 {
            Some(KeyPress::ShowTime)
        } else if fresh & (Self::KEY_PRESS | Self::DIRECTIONS) != 0 {
            Some(KeyPress::Other)
        } else {
            None
        }
    }

    pub(crate) fn buttons(self) -> Self {
        Self(self.0 & Self::ACTION)
    }

    pub const fn from_bits(bits: u16) -> Self {
        Self(bits)
    }

    pub const fn bits(self) -> u16 {
        self.0
    }

    #[inline]
    pub const fn contains(self, flag: u16) -> bool {
        (self.0 & flag) != 0
    }

    pub const fn left(self) -> bool {
        self.contains(Self::LEFT)
    }

    pub const fn right(self) -> bool {
        self.contains(Self::RIGHT)
    }

    pub const fn up(self) -> bool {
        self.contains(Self::UP)
    }

    pub const fn down(self) -> bool {
        self.contains(Self::DOWN)
    }

    pub const fn action(self) -> bool {
        self.contains(Self::ACTION)
    }
}
