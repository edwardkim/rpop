//! Level blueprint structures matching `EQ.S` (`dum blueprnt`, 2,304 bytes).
//!
//! Each `LEVEL0`..`LEVEL14` binary file in `01 POP Source/Levels/` maps directly
//! to this 2,304-byte (`$0900`) structure.

pub const NUM_ROOMS: usize = 24;
pub const TILES_PER_ROOM: usize = 30; // 10 columns x 3 rows
pub const ROOM_COLS: usize = 10;
pub const ROOM_ROWS: usize = 3;
pub const BLUEPRINT_SIZE: usize = 2304;

/// Adjacent room links for a single room (`MAP` table in `EQ.S`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RoomLinks {
    pub left: u8,
    pub right: u8,
    pub up: u8,
    pub down: u8,
}

/// Parsed 2,304-byte Apple II Prince of Persia level blueprint (`blueprnt`).
#[derive(Debug, Clone)]
pub struct Blueprint {
    /// Foreground tile IDs (bits 0..=4) and flags (bits 5..=7) for 24 rooms × 30 tiles.
    pub blue_type: [u8; NUM_ROOMS * TILES_PER_ROOM],
    /// Secondary modifier / background attributes for 24 rooms × 30 tiles.
    pub blue_spec: [u8; NUM_ROOMS * TILES_PER_ROOM],
    /// Door/button link locations (`LINKLOC`).
    pub link_loc: [u8; 256],
    /// Door/button link targets (`LINKMAP`).
    pub link_map: [u8; 256],
    /// Room connectivity graph (`MAP`: Left, Right, Up, Down for rooms 1..=24).
    pub room_links: [RoomLinks; NUM_ROOMS],
    /// Kid initial room (1-based), tile index (0..30), and facing (`0x00` right, `0xFF` left).
    pub kid_start_scrn: u8,
    pub kid_start_block: u8,
    pub kid_start_face: u8,
    /// Guard start block per room (`0x1E` = no guard).
    pub gd_start_block: [u8; NUM_ROOMS],
    /// Guard initial facing per room.
    pub gd_start_face: [u8; NUM_ROOMS],
    /// Guard AI skill / program index per room.
    pub gd_start_prog: [u8; NUM_ROOMS],
}

impl Blueprint {
    /// Parses a raw 2,304-byte `LEVEL*` binary file from `01 POP Source/Levels/`.
    pub fn from_bytes(data: &[u8]) -> Result<Self, &'static str> {
        if data.len() != BLUEPRINT_SIZE {
            return Err("invalid blueprint size: expected 2304 bytes");
        }

        let mut blue_type = [0u8; NUM_ROOMS * TILES_PER_ROOM];
        blue_type.copy_from_slice(&data[0..720]);

        let mut blue_spec = [0u8; NUM_ROOMS * TILES_PER_ROOM];
        blue_spec.copy_from_slice(&data[720..1440]);

        let mut link_loc = [0u8; 256];
        link_loc.copy_from_slice(&data[1440..1696]);

        let mut link_map = [0u8; 256];
        link_map.copy_from_slice(&data[1696..1952]);

        let mut room_links = [RoomLinks::default(); NUM_ROOMS];
        for (i, links) in room_links.iter_mut().enumerate() {
            let base = 1952 + i * 4;
            links.left = data[base];
            links.right = data[base + 1];
            links.up = data[base + 2];
            links.down = data[base + 3];
        }

        // `INFO` starts at offset 2048 (`0x800`).
        let info = &data[2048..2304];
        let kid_start_scrn = info[64];
        let kid_start_block = info[65];
        let kid_start_face = info[66];

        let mut gd_start_block = [0u8; NUM_ROOMS];
        gd_start_block.copy_from_slice(&info[71..95]);

        let mut gd_start_face = [0u8; NUM_ROOMS];
        gd_start_face.copy_from_slice(&info[95..119]);

        let mut gd_start_prog = [0u8; NUM_ROOMS];
        gd_start_prog.copy_from_slice(&info[167..191]);

        Ok(Self {
            blue_type,
            blue_spec,
            link_loc,
            link_map,
            room_links,
            kid_start_scrn,
            kid_start_block,
            kid_start_face,
            gd_start_block,
            gd_start_face,
            gd_start_prog,
        })
    }

    /// Returns `(tile_type_id, spec)` for a 1-based room number (`1..=24`) and tile (`0..30`).
    pub fn tile(&self, room_1based: u8, tile_idx: usize) -> Option<(u8, u8)> {
        if room_1based == 0 || usize::from(room_1based) > NUM_ROOMS || tile_idx >= TILES_PER_ROOM {
            return None;
        }
        let idx = (usize::from(room_1based) - 1) * TILES_PER_ROOM + tile_idx;
        Some((self.blue_type[idx] & 0x1F, self.blue_spec[idx]))
    }

    /// Returns raw `(blue_type, blue_spec)` including flag bits (`reqmask`, etc.).
    pub fn raw_tile(&self, room_1based: u8, tile_idx: usize) -> Option<(u8, u8)> {
        if room_1based == 0 || usize::from(room_1based) > NUM_ROOMS || tile_idx >= TILES_PER_ROOM {
            return None;
        }
        let idx = (usize::from(room_1based) - 1) * TILES_PER_ROOM + tile_idx;
        Some((self.blue_type[idx], self.blue_spec[idx]))
    }

    /// Updates the tile ID (`0..31`) preserving high flag bits, and updates `blue_spec`.
    pub fn set_tile(&mut self, room_1based: u8, tile_idx: usize, obj_id: u8, spec: u8) {
        if room_1based == 0 || usize::from(room_1based) > NUM_ROOMS || tile_idx >= TILES_PER_ROOM {
            return;
        }
        let idx = (usize::from(room_1based) - 1) * TILES_PER_ROOM + tile_idx;
        self.blue_type[idx] = (self.blue_type[idx] & 0xE0) | (obj_id & 0x1F);
        self.blue_spec[idx] = spec;
    }

    /// Updates only `blue_spec` for a room tile.
    pub fn set_spec(&mut self, room_1based: u8, tile_idx: usize, spec: u8) {
        if room_1based == 0 || usize::from(room_1based) > NUM_ROOMS || tile_idx >= TILES_PER_ROOM {
            return;
        }
        let idx = (usize::from(room_1based) - 1) * TILES_PER_ROOM + tile_idx;
        self.blue_spec[idx] = spec;
    }

    /// Counts how many rooms have an active guard (`gd_start_block < 30`).
    pub fn guard_count(&self) -> usize {
        self.gd_start_block.iter().filter(|&&b| b < 30).count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_wrong_size() {
        assert!(Blueprint::from_bytes(&[0u8; 100]).is_err());
    }

    #[test]
    fn parses_zeroed_blueprint() {
        let mut raw = [0u8; BLUEPRINT_SIZE];
        raw[2048 + 64] = 1; // kid starts in room 1
        raw[2048 + 65] = 12; // tile 12
        raw[2048 + 71..2048 + 95].fill(30); // no guards
        let bp = Blueprint::from_bytes(&raw).expect("valid 2304-byte blueprint");
        assert_eq!(bp.kid_start_scrn, 1);
        assert_eq!(bp.kid_start_block, 12);
        assert_eq!(bp.guard_count(), 0);
    }
}
