//! Room and plane rendering subsystem (`BGDATA.S`, `FRAMEADV.S`, `GRAFIX.S`, `GAMEBG.S`).

pub mod bgdata;
pub mod hud;
pub mod lists;
mod order;
pub mod room;

pub use bgdata::level_is_palace;
pub use hud::{
    draw_continue_banner, draw_level_banner, draw_princess_room_overlays, draw_strength_meters,
    draw_time_left_banner,
};
pub use lists::{DrawLists, resolve_bg_sprite};
pub use room::{AdjacentRooms, build_room_sure, init_blueprint_objects};
