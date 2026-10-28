use std::path::PathBuf;

use tauri::{AppHandle, Manager};

use crate::blocking;
use crate::error::AppError;

use super::{V1_DATABASE, V1_FOLDER_NAME};

#[tauri::command(rename_all = "snake_case")]
pub async fn find_v1_data(app: AppHandle) -> Result<Option<PathBuf>, AppError> {
    let folder = app.path().data_dir()?.join(V1_FOLDER_NAME);
    blocking::run(move || Ok(folder.join(V1_DATABASE).is_file().then_some(folder))).await
}
