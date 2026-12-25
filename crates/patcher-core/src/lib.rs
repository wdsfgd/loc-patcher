pub mod i18n;

use flate2::read::DeflateDecoder;
use i18n::{Lang, strings};
use slint::ComponentHandle;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

slint::include_modules!();

pub trait GameAdapter: Send + Sync + 'static {
    fn app_title(&self) -> &'static str;
    fn custom_json_filename(&self) -> &'static str;
    fn embedded_compressed_json(&self) -> &'static [u8];
    fn cover_image_bytes(&self) -> Option<&'static [u8]> {
        None
    }
    fn about_info(&self, lang: Lang) -> String {
        match lang {
            Lang::En => format!(
                "{}\n\nCreator: wdsfgd\nGitHub: https://github.com/wdsfgd\nNexusMods: https://www.nexusmods.com/profile/CIJEE",
                self.app_title()
            ),
            Lang::Id => format!(
                "{}\n\nPembuat: wdsfgd\nGitHub: https://github.com/wdsfgd\nNexusMods: https://www.nexusmods.com/profile/CIJEE",
                self.app_title()
            ),
            Lang::ZhCn => format!(
                "{}\n\n作者：wdsfgd\nGitHub：https://github.com/wdsfgd\nNexusMods：https://www.nexusmods.com/profile/CIJEE",
                self.app_title()
            ),
        }
    }
    fn detect_game_dir(&self) -> Option<PathBuf>;
    fn is_valid_game_dir(&self, dir: &Path) -> bool;
    fn install_patch(&self, dir: &Path, json_bytes: &[u8]) -> Result<String, String>;
    fn restore_backup(&self, dir: &Path) -> Result<bool, String>;
}

pub fn decode_embedded_json(compressed: &[u8]) -> Result<Vec<u8>, String> {
    let mut decoder = DeflateDecoder::new(compressed);
    let mut out = Vec::new();
    decoder
        .read_to_end(&mut out)
        .map_err(|e| format!("Failed to decompress embedded translation: {e}"))?;
    Ok(out)
}

fn custom_json_path(adapter: &dyn GameAdapter) -> PathBuf {
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."));
    exe_dir.join(adapter.custom_json_filename())
}

fn open_in_editor(path: &Path) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        Command::new("notepad.exe")
            .arg(path)
            .spawn()
            .map_err(|e| format!("Failed to launch notepad.exe: {e}"))?;
        return Ok(());
    }
    #[cfg(not(target_os = "windows"))]
    {
        if let Ok(editor) = std::env::var("EDITOR") {
            if !editor.trim().is_empty() && Command::new(&editor).arg(path).spawn().is_ok() {
                return Ok(());
            }
        }
        Command::new("xdg-open")
            .arg(path)
            .spawn()
            .map_err(|e| format!("Failed to launch editor (xdg-open): {e}"))?;
        Ok(())
    }
}

fn apply_lang(ui: &PatcherWindow, adapter: &dyn GameAdapter, lang: Lang, reset_status: bool) {
    let s = strings(lang);
    ui.set_subtitle_text(s.subtitle.into());
    ui.set_folder_label(s.folder_label.into());
    ui.set_browse_label(s.browse.into());
    ui.set_install_label(s.install.into());
    ui.set_edit_label(s.edit.into());
    ui.set_restore_label(s.restore.into());
    ui.set_about_label(s.about.into());
    ui.set_about_title(s.about_title.into());
    ui.set_about_body(adapter.about_info(lang).into());
    ui.set_close_label(s.close.into());
    ui.set_status_label(s.status_label.into());
    if reset_status {
        ui.set_is_error(false);
        ui.set_status_text(s.ready.into());
    }
}

pub fn run_gui<A: GameAdapter>(adapter: A) -> Result<(), slint::PlatformError> {
    let adapter = Arc::new(adapter);
    let ui = PatcherWindow::new()?;
    ui.set_app_title(adapter.app_title().into());

    if let Some(bytes) = adapter.cover_image_bytes() {
        if let Ok(dyn_img) = image::load_from_memory(bytes) {
            let rgb = dyn_img.to_rgb8();
            let buf = slint::SharedPixelBuffer::<slint::Rgb8Pixel>::clone_from_slice(
                rgb.as_raw(),
                rgb.width(),
                rgb.height(),
            );
            ui.set_cover_image(slint::Image::from_rgb8(buf));
            ui.set_has_cover(true);
        }
    }

    if let Some(dir) = adapter.detect_game_dir() {
        ui.set_game_path(dir.to_string_lossy().as_ref().into());
    }
    ui.set_lang_index(Lang::Id as i32);
    apply_lang(&ui, adapter.as_ref(), Lang::Id, true);

    {
        let ui_weak = ui.as_weak();
        let adapter = Arc::clone(&adapter);
        ui.on_language_selected(move |idx| {
            if let Some(ui) = ui_weak.upgrade() {
                apply_lang(
                    &ui,
                    adapter.as_ref(),
                    Lang::from_index(idx),
                    !ui.get_is_busy(),
                );
            }
        });
    }

    {
        let ui_weak = ui.as_weak();
        ui.on_browse_clicked(move || {
            if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                if let Some(ui) = ui_weak.upgrade() {
                    ui.set_game_path(dir.to_string_lossy().as_ref().into());
                }
            }
        });
    }

    {
        let ui_weak = ui.as_weak();
        let adapter = Arc::clone(&adapter);
        ui.on_install_clicked(move || {
            let Some(ui) = ui_weak.upgrade() else { return };
            if ui.get_is_busy() {
                return;
            }
            let lang = Lang::from_index(ui.get_lang_index());
            let s = strings(lang);
            let raw = ui.get_game_path().to_string();
            let dir = PathBuf::from(raw.trim());

            if raw.trim().is_empty() || !dir.is_dir() {
                ui.set_is_error(true);
                ui.set_status_text(s.err_no_folder.into());
                return;
            }
            if !adapter.is_valid_game_dir(&dir) {
                ui.set_is_error(true);
                ui.set_status_text(s.err_invalid_folder.into());
                return;
            }

            let custom_path = custom_json_path(adapter.as_ref());
            let (json_bytes, used_custom) = if custom_path.is_file() {
                match fs::read(&custom_path) {
                    Ok(b) => (b, true),
                    Err(e) => {
                        ui.set_is_error(true);
                        ui.set_status_text(format!("{}{e}", s.err_prefix).into());
                        return;
                    }
                }
            } else {
                match decode_embedded_json(adapter.embedded_compressed_json()) {
                    Ok(b) => (b, false),
                    Err(e) => {
                        ui.set_is_error(true);
                        ui.set_status_text(format!("{}{e}", s.err_prefix).into());
                        return;
                    }
                }
            };

            ui.set_is_busy(true);
            ui.set_is_error(false);
            ui.set_status_text(s.working_install.into());

            let ui_weak_done = ui.as_weak();
            let adapter_bg = Arc::clone(&adapter);
            std::thread::spawn(move || {
                let res = adapter_bg.install_patch(&dir, &json_bytes);
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(ui) = ui_weak_done.upgrade() {
                        let s = strings(Lang::from_index(ui.get_lang_index()));
                        ui.set_is_busy(false);
                        match res {
                            Ok(detail) => {
                                ui.set_is_error(false);
                                let base = if used_custom {
                                    s.ok_installed_custom
                                } else {
                                    s.ok_installed_embedded
                                };
                                ui.set_status_text(format!("{base}\n{detail}").into());
                            }
                            Err(e) => {
                                ui.set_is_error(true);
                                ui.set_status_text(format!("{}{e}", s.err_prefix).into());
                            }
                        }
                    }
                });
            });
        });
    }

    {
        let ui_weak = ui.as_weak();
        let adapter = Arc::clone(&adapter);
        ui.on_edit_clicked(move || {
            let Some(ui) = ui_weak.upgrade() else { return };
            if ui.get_is_busy() {
                return;
            }
            let s = strings(Lang::from_index(ui.get_lang_index()));
            let custom_path = custom_json_path(adapter.as_ref());

            if !custom_path.is_file() {
                match decode_embedded_json(adapter.embedded_compressed_json()) {
                    Ok(bytes) => {
                        if let Err(e) = fs::write(&custom_path, &bytes) {
                            ui.set_is_error(true);
                            ui.set_status_text(format!("{}{e}", s.err_prefix).into());
                            return;
                        }
                    }
                    Err(e) => {
                        ui.set_is_error(true);
                        ui.set_status_text(format!("{}{e}", s.err_prefix).into());
                        return;
                    }
                }
            }

            match open_in_editor(&custom_path) {
                Ok(()) => {
                    ui.set_is_error(false);
                    ui.set_status_text(
                        format!("{}\n({})", s.ok_opened_editor, custom_path.display()).into(),
                    );
                }
                Err(e) => {
                    ui.set_is_error(true);
                    ui.set_status_text(format!("{}{e}", s.err_prefix).into());
                }
            }
        });
    }

    {
        let ui_weak = ui.as_weak();
        let adapter = Arc::clone(&adapter);
        ui.on_restore_clicked(move || {
            let Some(ui) = ui_weak.upgrade() else { return };
            if ui.get_is_busy() {
                return;
            }
            let s = strings(Lang::from_index(ui.get_lang_index()));
            let raw = ui.get_game_path().to_string();
            let dir = PathBuf::from(raw.trim());

            if raw.trim().is_empty() || !dir.is_dir() {
                ui.set_is_error(true);
                ui.set_status_text(s.err_no_folder.into());
                return;
            }

            ui.set_is_busy(true);
            ui.set_is_error(false);
            ui.set_status_text(s.working_restore.into());

            let ui_weak_done = ui.as_weak();
            let adapter_bg = Arc::clone(&adapter);
            std::thread::spawn(move || {
                let res = adapter_bg.restore_backup(&dir);
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(ui) = ui_weak_done.upgrade() {
                        let s = strings(Lang::from_index(ui.get_lang_index()));
                        ui.set_is_busy(false);
                        match res {
                            Ok(true) => {
                                ui.set_is_error(false);
                                ui.set_status_text(s.ok_restored.into());
                            }
                            Ok(false) => {
                                ui.set_is_error(true);
                                ui.set_status_text(s.err_no_backup.into());
                            }
                            Err(e) => {
                                ui.set_is_error(true);
                                ui.set_status_text(format!("{}{e}", s.err_prefix).into());
                            }
                        }
                    }
                });
            });
        });
    }

    ui.run()
}
