use std::fs;

use serde::Serialize;
use tauri::AppHandle;

use super::SavesFolder;
use crate::error::AppError;
use crate::paths::file_name_string;
use crate::time::unix_seconds;

#[derive(Serialize)]
pub struct SaveFile {
    file_name: String,
    size_bytes: u64,
    modified_at: i64,
}

#[tauri::command(rename_all = "snake_case")]
pub async fn list_saves(app: AppHandle, app_id: u32) -> Result<Vec<SaveFile>, AppError> {
    let folder = SavesFolder::of(&app, app_id)?;
    tauri::async_runtime::spawn_blocking(move || {
        if !folder.path.is_dir() {
            return Ok(Vec::new());
        }
        let mut saves = Vec::new();
        for entry in fs::read_dir(&folder.path)? {
            let entry = entry?;
            let path = entry.path();
            if !folder.holds_save(&path) {
                continue;
            }
            let metadata = entry.metadata()?;
            if !metadata.is_file() {
                continue;
            }
            let modified_at = metadata
                .modified()
                .ok()
                .and_then(unix_seconds)
                .map(|seconds| seconds as i64)
                .unwrap_or_default();
            saves.push(SaveFile {
                file_name: file_name_string(&path),
                size_bytes: metadata.len(),
                modified_at,
            });
        }
        Ok(saves)
    })
    .await?
}
