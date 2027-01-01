//! Character state structures corresponding to `Char` variables in `EQ.S` / `CTRL.S`.

/// Character facing direction (`0x00` = Right, `0xFF` = Left in 6502 source).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Direction {
    #[default]
    Right,
    Left,
}

impl Direction {
    /// `GETOPDIST` (CTRLSUBS.S). The unsigned width check excludes negative distances.
    pub(crate) fn opponent_distance(self, x: i16, other_x: i16, other_face: Self) -> i16 {
        const WIDTH: i16 = 13;
        let dx = other_x.saturating_sub(x).clamp(-127, 127);
        let forward = if self == Self::Left { -dx } else { dx };
        if self != other_face && (0..127 - WIDTH).contains(&forward) {
            forward + WIDTH
        } else {
            forward
        }
    }
}

/// Character identity (`CharID` in `GAMEEQ.S`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum CharId {
    #[default]
    Kid = 0,
    Shadow = 1,
    Guard = 2,
    Vizier = 3,
    Skeleton = 4,
    Princess = 5,
    Mouse = 6,
}

/// Core character state record (Kid or active opponent).
#[derive(Debug, Clone, Default)]
pub struct Character {
    pub id: CharId,
    pub room: u8,
    pub x: i16,
    pub y: i16,
    pub vel_x: i8,
    pub vel_y: i8,
    pub face: Direction,
    pub frame: u8,
    pub seq_ptr: u16,
    pub action: u8,
    pub alive: i8,
    pub hp: u8,
    pub max_hp: u8,
    pub has_sword: bool,
}
