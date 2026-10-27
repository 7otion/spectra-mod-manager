use std::path::PathBuf;

use tauri::{AppHandle, Manager};

use crate::error::AppError;

use super::{PackIndexes, shared_files};

#[tauri::command(rename_all = "snake_case")]
pub async fn conflict_files(
    app: AppHandle,
    app_id: u32,
    folder: PathBuf,
    other: PathBuf,
) -> Result<Vec<String>, AppError> {
    tauri::async_runtime::spawn_blocking(move || {
        let indexes = app.state::<PackIndexes>();
        indexes.read(&app, app_id, |index| {
            match (index.mods.get(&folder), index.mods.get(&other)) {
                (Some(a), Some(b)) => shared_files(a, b).into_iter().map(str::to_owned).collect(),
                _ => Vec::new(),
            }
        })
    })
    .await
    .map_err(|error| AppError::Custom(error.to_string()))?
}
