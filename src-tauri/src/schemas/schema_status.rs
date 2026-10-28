use serde::Serialize;
use tauri::AppHandle;

use crate::blocking;
use crate::error::AppError;

use super::{InstalledSchema, SchemaFiles};

#[derive(Serialize)]
pub struct SchemaStatus {
    supported: bool,
    installed: Option<InstalledSchema>,
}

#[tauri::command(rename_all = "snake_case")]
pub async fn schema_status(app: AppHandle, app_id: u32) -> Result<SchemaStatus, AppError> {
    let files = SchemaFiles::for_game(&app, app_id)?;
    blocking::run(move || {
        Ok(match files {
            None => SchemaStatus {
                supported: false,
                installed: None,
            },
            Some(files) => SchemaStatus {
                supported: true,
                installed: files.installed(),
            },
        })
    })
    .await
}
