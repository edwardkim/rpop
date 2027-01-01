use pop_assets::{inspect_image_table, load_level_blueprint, stage_pages_assets, stage_web_assets};
use std::env;
use std::fs;
use std::path::PathBuf;

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let default_root = PathBuf::from("reference/Prince-of-Persia-Apple-II/01 POP Source");

    if let Some("stage" | "stage-pages") = args.first().map(String::as_str) {
        let pages = args[0] == "stage-pages";
        let src = args.get(1).map(PathBuf::from).unwrap_or(default_root);
        let dst = args.get(2).map(PathBuf::from).unwrap_or_else(|| {
            PathBuf::from(if pages {
                "web/dist-pages/assets"
            } else {
                "web/public/assets"
            })
        });
        let result = if pages {
            let pack = args
                .get(3)
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from("third_party/princejs"));
            stage_pages_assets(&src, &dst, &pack)
        } else {
            stage_web_assets(&src, &dst)
        };
        match result {
            Ok((imgs, lvls)) => {
                println!(
                    "Staged {imgs} image tables and {lvls} levels into {}",
                    dst.display()
                );
            }
            Err(err) => {
                eprintln!("Stage failed: {err}");
                std::process::exit(1);
            }
        }
        return;
    }

    let root = args.first().map(PathBuf::from).unwrap_or(default_root);
    let levels_dir = root.join("Levels");
    let images_dir = root.join("Images");

    println!("Inspecting Apple II POP assets under: {}", root.display());

    if levels_dir.is_dir() {
        println!("\n== Levels ==");
        let mut entries: Vec<_> = fs::read_dir(&levels_dir)
            .expect("read Levels dir")
            .filter_map(Result::ok)
            .collect();
        entries.sort_by_key(|e| e.file_name());

        for entry in entries {
            let path = entry.path();
            match load_level_blueprint(&path) {
                Ok(bp) => println!(
                    "  {:8} | kid=(room {:2}, tile {:2}, face 0x{:02X}) | guards={:2}",
                    entry.file_name().to_string_lossy(),
                    bp.kid_start_scrn,
                    bp.kid_start_block,
                    bp.kid_start_face,
                    bp.guard_count()
                ),
                Err(err) => println!(
                    "  {:8} | ERROR: {}",
                    entry.file_name().to_string_lossy(),
                    err
                ),
            }
        }
    } else {
        eprintln!("Levels directory not found: {}", levels_dir.display());
    }

    if images_dir.is_dir() {
        println!("\n== Image Tables (full sprite validation) ==");
        let mut entries: Vec<_> = fs::read_dir(&images_dir)
            .expect("read Images dir")
            .filter_map(Result::ok)
            .collect();
        entries.sort_by_key(|e| e.file_name());

        for entry in entries {
            match inspect_image_table(entry.path()) {
                Ok(info) => println!(
                    "  {:18} | {:5} bytes | {:3} sprites | max={}x{} (bytes x lines)",
                    info.file_name,
                    info.total_bytes,
                    info.entry_count,
                    info.max_width_bytes,
                    info.max_height_lines
                ),
                Err(err) => println!("  ERROR: {err}"),
            }
        }
    }
}
