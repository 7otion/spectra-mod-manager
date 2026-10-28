use std::fs;

use tauri::AppHandle;

use super::{LANGUAGE_EXTENSION, LanguagePack, languages_folder};
use crate::blocking;
use crate::error::AppError;
use crate::paths::has_extension;

#[tauri::command(rename_all = "snake_case")]
pub async fn list_language_packs(app: AppHandle) -> Result<Vec<serde_json::Value>, AppError> {
    blocking::run(move || {
        let mut packs = Vec::new();
        for entry in fs::read_dir(languages_folder(&app)?)? {
            let file = entry?.path();
            if !has_extension(&file, LANGUAGE_EXTENSION) {
                continue;
            }
            match LanguagePack::read(&file) {
                Ok(pack) => packs.push(pack.table),
                Err(error) => {
                    tracing::warn!(file = %file.display(), "skipped a language file: {error}")
                }
            }
        }
        Ok(packs)
    })
    .await
}
