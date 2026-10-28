use tauri::AppHandle;

use crate::blocking;
use crate::error::AppError;

use super::SchemaFiles;

#[tauri::command(rename_all = "snake_case")]
pub async fn remove_schema(app: AppHandle, app_id: u32) -> Result<(), AppError> {
    let files = SchemaFiles::required(&app, app_id)?;
    blocking::run(move || {
        for path in [files.path(), files.sidecar()] {
            if path.exists() {
                trash::delete(&path)?;
            }
        }
        Ok(())
    })
    .await
}
