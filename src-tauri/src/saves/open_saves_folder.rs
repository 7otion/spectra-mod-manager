use tauri::AppHandle;
use tauri_plugin_opener::OpenerExt;

use super::SavesFolder;
use crate::blocking;
use crate::error::AppError;

#[tauri::command(rename_all = "snake_case")]
pub async fn open_saves_folder(app: AppHandle, app_id: u32) -> Result<(), AppError> {
    let folder = SavesFolder::of(&app, app_id)?.path;
    blocking::run(move || {
        if !folder.is_dir() {
            return Err(AppError::Custom(format!(
                "{} doesn't exist.",
                folder.display()
            )));
        }
        app.opener()
            .open_path(folder.to_string_lossy(), None::<&str>)?;
        Ok(())
    })
    .await
}
