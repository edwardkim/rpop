//! Game state and top-level control flow (`MASTER.S`, `TOPCTRL.S`).

pub mod character;
pub mod level;

use character::Character;

/// High-level game screen / phase matching `MASTER.S` & `TOPCTRL.S`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GamePhase {
    #[default]
    TitleBootstrap,
    AttractDemo,
    Playing,
    Cutscene,
    Paused,
}

/// Root game state migrated incrementally from 6502 zero-page and auxmem variables.
#[derive(Debug, Clone, Default)]
pub struct GameState {
    pub phase: GamePhase,
    pub level_num: u8,
    pub current_room: u8,
    pub tick_count: u64,
    pub kid: Character,
    pub opp: Character,
}
