//! `pop-assets`: Parser, validator, and local staging utilities for original
//! Apple II Prince of Persia levels, image tables and packed screens.

use pop_core::game::level::Blueprint;
use pop_core::video::unpack::try_sng_expand;
use pop_core::video::{HGR_BYTES_PER_LINE, HgrPage, ImageTable, SCREEN_HEIGHT};
use std::fs;
use std::path::Path;

// MASTER.S:100–110 names the packed screens by their load addresses.
// These local filenames limit staging to the screens used by the engine.
const PACKED_SCREENS: [&str; 8] = [
    "PAC.PROOM",
    "PAC.SPLASH",
    "DEL.PRESENTS",
    "DEL.BYLINE",
    "DEL.TITLE",
    "PAC.PROLOG",
    "PAC.SUMUP",
    "PAC.EPILOG",
];

/// Summary of a parsed Apple II `IMG.*` image table validated via `pop_core::video::ImageTable`.
#[derive(Debug, Clone)]
pub struct ImageTableSummary {
    pub file_name: String,
    pub total_bytes: usize,
    pub entry_count: usize,
    pub max_width_bytes: u8,
    pub max_height_lines: u8,
}

/// Loads and parses an Apple II `LEVEL0`..`LEVEL14` blueprint file.
pub fn load_level_blueprint(path: impl AsRef<Path>) -> Result<Blueprint, String> {
    let bytes = fs::read(path.as_ref())
        .map_err(|e| format!("failed to read {}: {e}", path.as_ref().display()))?;
    Blueprint::from_bytes(&bytes).map_err(|e| e.to_string())
}

/// Loads and fully parses an Apple II `IMG.*` image table.
pub fn load_image_table(path: impl AsRef<Path>) -> Result<ImageTable, String> {
    let bytes = fs::read(path.as_ref())
        .map_err(|e| format!("failed to read {}: {e}", path.as_ref().display()))?;
    ImageTable::from_bytes(&bytes)
}

/// Validates and summarizes an Apple II Prince of Persia image table (`IMG.*`).
pub fn inspect_image_table(path: impl AsRef<Path>) -> Result<ImageTableSummary, String> {
    let path = path.as_ref();
    let bytes = fs::read(path).map_err(|e| format!("failed to read {}: {e}", path.display()))?;
    let table = ImageTable::from_bytes(&bytes)?;

    let mut max_w = 0u8;
    let mut max_h = 0u8;
    for (_, sp) in table.iter() {
        max_w = max_w.max(sp.width);
        max_h = max_h.max(sp.height);
    }

    let file_name = path
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();

    Ok(ImageTableSummary {
        file_name,
        total_bytes: bytes.len(),
        entry_count: table.len(),
        max_width_bytes: max_w,
        max_height_lines: max_h,
    })
}

fn read_screen(path: &Path) -> Result<Vec<u8>, String> {
    fs::read(path).map_err(|e| format!("failed to read {}: {e}", path.display()))
}

/// Build the room without actors or an hourglass. DRAZ/IP/PAC.PROOM is a
/// study with two people already drawn into the background. DRAZ/SS/PAC.HG
/// has no people, and PAC.SS4 shows the unobstructed floor beneath the glass.
pub fn load_princess_room(source_root: &Path) -> Result<Option<Vec<u8>>, String> {
    let custom = source_root.join("Screens/PAC.PROOM");
    if custom.is_file() {
        return read_screen(&custom).map(Some);
    }

    compose_room_from_studies(source_root)
}

fn compose_room_from_studies(source_root: &Path) -> Result<Option<Vec<u8>>, String> {
    let scenes = source_root.join("../04 Support/DRAZ/SS");
    let room = scenes.join("PAC.HG");
    let floor = scenes.join("PAC.SS4");
    if !room.is_file() || !floor.is_file() {
        return Ok(None);
    }
    let decode = |path: &Path| -> Result<HgrPage, String> {
        try_sng_expand(&read_screen(path)?)
            .ok_or_else(|| format!("incomplete room screen: {}", path.display()))
    };
    let room = decode(&room)?;
    let floor = decode(&floor)?;

    // SNGEXPAND accepts literal seven-bit bytes in reverse column order.
    // The glass covers pixels 132..153, starting at the last bit of byte 18.
    let mut screen = Vec::with_capacity(HGR_BYTES_PER_LINE * SCREEN_HEIGHT);
    for x in (0..HGR_BYTES_PER_LINE).rev() {
        for y in (0..SCREEN_HEIGHT).rev() {
            let mut byte = room.read_byte(x, y);
            if (18..=21).contains(&x) && (127..=152).contains(&y) {
                let mask = if x == 18 { 0x40 } else { 0x7f };
                byte = (byte & !mask) | (floor.read_byte(x, y) & mask);
            }
            screen.push(byte & 0x7f);
        }
    }
    Ok(Some(screen))
}

/// Copies images, levels and optional screens into the local web assets folder
/// and writes a `manifest.json` index.
pub fn stage_web_assets(
    source_root: impl AsRef<Path>,
    dest_dir: impl AsRef<Path>,
) -> Result<(usize, usize), String> {
    stage_assets(source_root.as_ref(), dest_dir.as_ref(), None)
}

/// Pages requires a complete, explicitly selected PrinceJS pack.
pub fn stage_pages_assets(
    source_root: &Path,
    dest_dir: &Path,
    pack: &Path,
) -> Result<(usize, usize), String> {
    stage_assets(source_root, dest_dir, Some(pack))
}

fn stage_assets(
    source_root: &Path,
    dest_dir: &Path,
    pages_pack: Option<&Path>,
) -> Result<(usize, usize), String> {
    let images_src = source_root.join("Images");
    let levels_src = source_root.join("Levels");

    if !images_src.is_dir() || !levels_src.is_dir() {
        return Err(format!(
            "expected Images/ and Levels/ under {}",
            source_root.display()
        ));
    }

    let images_dst = dest_dir.join("images");
    let levels_dst = dest_dir.join("levels");
    fs::create_dir_all(&images_dst).map_err(|e| e.to_string())?;
    fs::create_dir_all(&levels_dst).map_err(|e| e.to_string())?;

    let mut image_names = Vec::new();
    let mut img_entries: Vec<_> = fs::read_dir(&images_src)
        .map_err(|e| e.to_string())?
        .filter_map(Result::ok)
        .collect();
    img_entries.sort_by_key(|e| e.file_name());

    for entry in img_entries {
        let name = entry.file_name().to_string_lossy().into_owned();
        if !name.starts_with("IMG.") {
            continue;
        }
        // Validate before copying
        load_image_table(entry.path())?;
        fs::copy(entry.path(), images_dst.join(&name)).map_err(|e| e.to_string())?;
        image_names.push(name);
    }

    let mut level_names = Vec::new();
    let mut lvl_entries: Vec<_> = fs::read_dir(&levels_src)
        .map_err(|e| e.to_string())?
        .filter_map(Result::ok)
        .collect();
    lvl_entries.sort_by_key(|e| e.file_name());

    for entry in lvl_entries {
        let name = entry.file_name().to_string_lossy().into_owned();
        if !name.starts_with("LEVEL") {
            continue;
        }
        load_level_blueprint(entry.path())?;
        fs::copy(entry.path(), levels_dst.join(&name)).map_err(|e| e.to_string())?;
        level_names.push(name);
    }

    // Resolve each file independently, preferring user-supplied screens.
    let mut screen_names = Vec::new();
    let screen_dirs = [
        source_root.join("Screens"),
        source_root.join("../04 Support/DRAZ/IP"),
    ];
    let screens_dst = dest_dir.join("screens");
    for name in PACKED_SCREENS {
        let bytes = if pages_pack.is_some() {
            if name != "PAC.PROOM" {
                continue;
            }
            Some(compose_room_from_studies(source_root)?.ok_or("missing PAC.HG or PAC.SS4")?)
        } else if name == "PAC.PROOM" {
            load_princess_room(source_root)?
        } else {
            screen_dirs
                .iter()
                .map(|dir| dir.join(name))
                .find(|p| p.is_file())
                .map(|path| read_screen(&path))
                .transpose()?
        };
        if let Some(bytes) = bytes {
            fs::create_dir_all(&screens_dst).map_err(|e| e.to_string())?;
            fs::write(screens_dst.join(name), bytes)
                .map_err(|e| format!("failed to stage {name}: {e}"))?;
            screen_names.push(name);
        }
    }

    let local = source_root.join("../../PrinceJS/src/assets");
    let pack = pages_pack.unwrap_or(&local);
    let copy_pack = |input: &str, output: &str, names: &[&str]| -> Result<Vec<String>, String> {
        let mut files = Vec::new();
        let dst = dest_dir.join(output);
        for &name in names {
            let path = pack.join(input).join(name);
            if pages_pack.is_none() && !path.is_file() {
                continue;
            }
            fs::create_dir_all(&dst).map_err(|e| e.to_string())?;
            fs::copy(&path, dst.join(name)).map_err(|e| format!("{}: {e}", path.display()))?;
            files.push(name.to_string());
        }
        Ok(files)
    };
    let title_files = copy_pack("gfx", "title", &["title.png", "title.json"])?;
    let audio_files = copy_pack(
        "audio",
        "audio",
        &["music.ogg", "music.json", "sounds.ogg", "sounds.json"],
    )?;

    let images_json = image_names
        .iter()
        .map(|s| format!("\"{s}\""))
        .collect::<Vec<_>>()
        .join(", ");
    let levels_json = level_names
        .iter()
        .map(|s| format!("\"{s}\""))
        .collect::<Vec<_>>()
        .join(", ");
    let screens_json = screen_names
        .iter()
        .map(|s| format!("\"{s}\""))
        .collect::<Vec<_>>()
        .join(", ");
    let title_json = title_files
        .iter()
        .map(|s| format!("\"{s}\""))
        .collect::<Vec<_>>()
        .join(", ");
    let audio_json = audio_files
        .iter()
        .map(|s| format!("\"{s}\""))
        .collect::<Vec<_>>()
        .join(", ");
    let manifest = format!(
        "{{\n  \"images\": [{images_json}],\n  \"levels\": [{levels_json}],\n  \"screens\": [{screens_json}],\n  \"title\": [{title_json}],\n  \"audio\": [{audio_json}]\n}}\n"
    );
    fs::write(dest_dir.join("manifest.json"), manifest).map_err(|e| e.to_string())?;

    Ok((image_names.len(), level_names.len()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn optional_screens_are_staged_once_in_manifest_order() {
        let id = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let tmp = std::env::temp_dir().join(format!("pop-screens-{}-{id}", std::process::id()));
        fs::create_dir(&tmp).unwrap();
        let src = tmp.join("reference/game/01 POP Source");
        let dst = tmp.join("assets");
        for subdir in ["Levels", "Images"] {
            fs::create_dir_all(src.join(subdir)).unwrap();
        }
        let manifest = || fs::read_to_string(dst.join("manifest.json")).unwrap();
        assert_eq!(stage_web_assets(&src, &dst).unwrap(), (0, 0));
        assert!(manifest().contains("\"screens\": []"));

        let local = src.join("Screens");
        let draz = src.join("../04 Support/DRAZ/IP");
        fs::create_dir_all(&local).unwrap();
        fs::create_dir_all(&draz).unwrap();
        for name in ["PAC.PROOM", "PAC.SPLASH", "DEL.TITLE", "PAC.UNRELATED"] {
            fs::write(draz.join(name), b"fallback").unwrap();
        }
        stage_web_assets(&src, &dst).unwrap();
        assert!(manifest().contains(r#""screens": ["PAC.SPLASH", "DEL.TITLE"]"#));

        let scenes = src.join("../04 Support/DRAZ/SS");
        fs::create_dir_all(&scenes).unwrap();
        fs::write(scenes.join("PAC.HG"), [0xfe, 0, 0x7f].repeat(30)).unwrap();
        fs::write(scenes.join("PAC.SS4"), [0xfe, 0, 0].repeat(30)).unwrap();
        stage_web_assets(&src, &dst).unwrap();
        let staged = fs::read(dst.join("screens/PAC.PROOM")).unwrap();
        let room = try_sng_expand(&staged).unwrap();
        assert_eq!(room.read_byte(18, 128), 0xbf);
        assert_eq!(room.read_byte(19, 127), 0x80);
        assert_eq!(room.read_byte(21, 152), 0x80);
        assert_eq!(room.read_byte(21, 153), 0xff);
        assert_eq!(room.read_byte(22, 140), 0xff);

        for name in [
            "PAC.PROOM",
            "PAC.SPLASH",
            "DEL.PRESENTS",
            "DEL.BYLINE",
            "PAC.PROLOG",
            "PAC.SUMUP",
            "PAC.EPILOG",
            "DEL.OTHER",
        ] {
            fs::write(local.join(name), b"local").unwrap();
        }
        stage_web_assets(&src, &dst).unwrap();
        let screens = dst.join("screens");
        assert_eq!(fs::read_dir(&screens).unwrap().count(), 8);
        assert_eq!(fs::read(screens.join("PAC.PROOM")).unwrap(), b"local");
        assert_eq!(fs::read(screens.join("PAC.SPLASH")).unwrap(), b"local");
        assert_eq!(fs::read(screens.join("DEL.TITLE")).unwrap(), b"fallback");
        assert!(manifest().contains(concat!(
            r#""screens": ["PAC.PROOM", "PAC.SPLASH", "DEL.PRESENTS", "DEL.BYLINE", "#,
            r#""DEL.TITLE", "PAC.PROLOG", "PAC.SUMUP", "PAC.EPILOG"]"#
        )));
        // Pages must ignore local screen overrides and supplemental assets.
        let extra = tmp.join("reference/PrinceJS/src/assets");
        for file in ["gfx/title.png", "audio/music.ogg"] {
            let path = extra.join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, b"local-only").unwrap();
        }
        let pages = tmp.join("pages");
        let pack = tmp.join("third_party/princejs");
        assert!(stage_pages_assets(&src, &pages, &pack).is_err());
        for file in [
            "gfx/title.png",
            "gfx/title.json",
            "audio/music.json",
            "audio/music.ogg",
            "audio/sounds.json",
            "audio/sounds.ogg",
            "audio/unrelated.ogg",
        ] {
            let path = pack.join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, b"release").unwrap();
        }
        stage_pages_assets(&src, &pages, &pack).unwrap();
        assert_eq!(fs::read(pages.join("screens/PAC.PROOM")).unwrap(), staged);
        assert_eq!(fs::read_dir(pages.join("screens")).unwrap().count(), 1);
        assert_eq!(fs::read(pages.join("title/title.png")).unwrap(), b"release");
        assert_eq!(fs::read(pages.join("audio/music.ogg")).unwrap(), b"release");
        assert_eq!(fs::read_dir(pages.join("audio")).unwrap().count(), 4);
        fs::remove_dir_all(tmp).unwrap();
    }
}
