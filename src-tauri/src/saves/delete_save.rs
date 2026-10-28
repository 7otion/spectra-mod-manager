use tauri::AppHandle;

use super::{SaveFileName, SavesFolder};
use crate::blocking;
use crate::error::AppError;

#[tauri::command(rename_all = "snake_case")]
pub async fn delete_save(
    app: AppHandle,
    app_id: u32,
    file_name: SaveFileName,
) -> Result<(), AppError> {
    let path = SavesFolder::of(&app, app_id)?.save_path(&file_name)?;
    blocking::run(move || {
        trash::delete(&path)?;
        Ok(())
    })
    .await
}
