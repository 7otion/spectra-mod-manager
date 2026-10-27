use std::path::PathBuf;

use crate::error::AppError;

use super::{V1Data, V1Source};

#[tauri::command(rename_all = "snake_case")]
pub async fn read_v1_data(folder: PathBuf, app_id: u32) -> Result<V1Data, AppError> {
    V1Source::at(&folder)?.read(app_id).await
}
