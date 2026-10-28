use tauri::AppHandle;
use tauri_plugin_opener::OpenerExt;

use crate::blocking;
use crate::error::AppError;

#[tauri::command(rename_all = "snake_case")]
pub async fn open_logs_folder(app: AppHandle) -> Result<(), AppError> {
    let folder = super::folder(&app)?;
    blocking::run(move || {
        app.opener()
            .open_path(folder.to_string_lossy(), None::<&str>)?;
        Ok(())
    })
    .await
}
