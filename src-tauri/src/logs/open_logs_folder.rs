use tauri::AppHandle;
use tauri_plugin_opener::OpenerExt;

use crate::error::AppError;

#[tauri::command(rename_all = "snake_case")]
pub fn open_logs_folder(app: AppHandle) -> Result<(), AppError> {
    let folder = super::folder(&app)?;
    app.opener()
        .open_path(folder.to_string_lossy(), None::<&str>)
        .map_err(|error| AppError::Custom(error.to_string()))
}
