use tauri::AppHandle;

use crate::error::AppError;

#[tauri::command(rename_all = "snake_case")]
pub async fn delete_save(app: AppHandle, app_id: u32, file_name: String) -> Result<(), AppError> {
    let (_, folder) = super::saves_folder(&app, app_id)?;
    let path = folder.join(&file_name);
    if path.parent() != Some(folder.as_path()) {
        return Err(AppError::Custom(format!(
            "{file_name} isn't a save file name."
        )));
    }
    tauri::async_runtime::spawn_blocking(move || {
        trash::delete(&path)?;
        Ok(())
    })
    .await
    .map_err(|error| AppError::Custom(error.to_string()))?
}
