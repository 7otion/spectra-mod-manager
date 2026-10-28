use serde::Serialize;
use tauri::AppHandle;

use crate::error::AppError;

use super::{InstalledSchema, SchemaFiles};

#[derive(Serialize)]
pub struct SchemaStatus {
    supported: bool,
    installed: Option<InstalledSchema>,
}

#[tauri::command(rename_all = "snake_case")]
pub fn schema_status(app: AppHandle, app_id: u32) -> Result<SchemaStatus, AppError> {
    Ok(match SchemaFiles::for_game(&app, app_id)? {
        None => SchemaStatus {
            supported: false,
            installed: None,
        },
        Some(files) => SchemaStatus {
            supported: true,
            installed: files.installed(),
        },
    })
}
