use tauri::State;

use super::Downloads;
use crate::error::AppError;

#[tauri::command(rename_all = "snake_case")]
pub async fn pause_download(downloads: State<'_, Downloads>, id: i64) -> Result<bool, AppError> {
    Ok(downloads.pause(id).await)
}
