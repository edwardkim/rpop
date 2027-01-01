use pop_core::Engine;
use pop_core::game::level::{BLUEPRINT_SIZE, Blueprint};
use pop_core::render::bgdata::FLOOR;

pub fn flat_level() -> Blueprint {
    let mut bp = Blueprint::from_bytes(&[0; BLUEPRINT_SIZE]).unwrap();
    bp.blue_type.fill(FLOOR);
    bp.gd_start_block.fill(30);
    bp.kid_start_scrn = 1;
    bp.kid_start_block = 5;
    bp
}

pub fn play(level: u8, bp: Blueprint) -> Engine {
    let mut engine = Engine::new();
    engine.levels.insert(level, bp);
    engine.select_level(level);
    engine
}
