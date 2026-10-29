use tauri::{AppHandle, Manager};
use tauri_plugin_opener::OpenerExt;

use super::THIRD_PARTY_FILE;
use crate::blocking;
use crate::error::AppError;

#[tauri::command(rename_all = "snake_case")]
pub async fn open_third_party_licences(app: AppHandle) -> Result<(), AppError> {
    let file = app.path().resource_dir()?.join(THIRD_PARTY_FILE);
    blocking::run(move || {
        app.opener()
            .open_path(file.to_string_lossy(), None::<&str>)?;
        Ok(())
    })
    .await
}
