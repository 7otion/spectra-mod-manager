use std::fs;
use std::time::UNIX_EPOCH;

use serde::Serialize;
use tauri::AppHandle;

use crate::error::AppError;

#[derive(Serialize)]
pub struct SaveFile {
    file_name: String,
    size_bytes: u64,
    modified_at: i64,
}

#[tauri::command(rename_all = "snake_case")]
pub async fn list_saves(app: AppHandle, app_id: u32) -> Result<Vec<SaveFile>, AppError> {
    let (game, folder) = super::saves_folder(&app, app_id)?;
    let extension = game.save_extension();
    tauri::async_runtime::spawn_blocking(move || {
        if !folder.is_dir() {
            return Ok(Vec::new());
        }
        let mut saves = Vec::new();
        for entry in fs::read_dir(&folder)? {
            let entry = entry?;
            let path = entry.path();
            if path.extension().and_then(|value| value.to_str()) != Some(extension) {
                continue;
            }
            let metadata = entry.metadata()?;
            if !metadata.is_file() {
                continue;
            }
            let modified_at = metadata
                .modified()
                .ok()
                .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
                .map(|duration| duration.as_secs() as i64)
                .unwrap_or_default();
            saves.push(SaveFile {
                file_name: entry.file_name().to_string_lossy().into_owned(),
                size_bytes: metadata.len(),
                modified_at,
            });
        }
        Ok(saves)
    })
    .await
    .map_err(|error| AppError::Custom(error.to_string()))?
}
