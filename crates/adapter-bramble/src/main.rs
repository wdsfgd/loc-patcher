#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod locres_pak;

use patcher_core::{GameAdapter, decode_embedded_json};
use std::path::{Path, PathBuf};

static EMBEDDED_JSON_DEFLATE: &[u8] = include_bytes!("../data/id.json.deflate");
static COVER_IMAGE_JPG: &[u8] = include_bytes!("../data/cover.jpg");

struct BrambleAdapter;

impl GameAdapter for BrambleAdapter {
    fn app_title(&self) -> &'static str {
        "Bramble: The Mountain King — Localization Patcher"
    }

    fn custom_json_filename(&self) -> &'static str {
        "bramble_id.json"
    }

    fn embedded_compressed_json(&self) -> &'static [u8] {
        EMBEDDED_JSON_DEFLATE
    }

    fn cover_image_bytes(&self) -> Option<&'static [u8]> {
        Some(COVER_IMAGE_JPG)
    }

    fn detect_game_dir(&self) -> Option<PathBuf> {
        let cwd = std::env::current_dir().ok()?;
        if self.is_valid_game_dir(&cwd) {
            return Some(cwd);
        }
        if let Some(parent) = cwd.parent() {
            if self.is_valid_game_dir(parent) {
                return Some(parent.to_path_buf());
            }
        }
        None
    }

    fn is_valid_game_dir(&self, dir: &Path) -> bool {
        locres_pak::is_valid_game_dir(dir)
    }

    fn install_patch(&self, dir: &Path, json_bytes: &[u8]) -> Result<String, String> {
        locres_pak::apply_patch(dir, json_bytes)
    }

    fn restore_backup(&self, dir: &Path) -> Result<bool, String> {
        locres_pak::restore(dir)
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() >= 3 && args[1] == "--install" {
        let dir = PathBuf::from(&args[2]);
        let json_bytes = if args.len() >= 4 {
            std::fs::read(&args[3]).expect("read custom json")
        } else {
            decode_embedded_json(EMBEDDED_JSON_DEFLATE).expect("decode embedded json")
        };
        match locres_pak::apply_patch(&dir, &json_bytes) {
            Ok(msg) => println!("{msg}"),
            Err(e) => {
                eprintln!("Error: {e}");
                std::process::exit(1);
            }
        }
        return;
    }
    if args.len() >= 3 && args[1] == "--restore" {
        let dir = PathBuf::from(&args[2]);
        match locres_pak::restore(&dir) {
            Ok(true) => println!("Removed Indonesian patch pak and restored original game."),
            Ok(false) => {
                eprintln!("No patch pak found.");
                std::process::exit(1);
            }
            Err(e) => {
                eprintln!("Error: {e}");
                std::process::exit(1);
            }
        }
        return;
    }

    if let Err(e) = patcher_core::run_gui(BrambleAdapter) {
        eprintln!("GUI error: {e}");
        std::process::exit(1);
    }
}
