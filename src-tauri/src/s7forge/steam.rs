use tauri::AppHandle;

use super::{S7forgeArgs, run};
use crate::error::AppError;

pub async fn app_installation_path(app: &AppHandle, app_id: u32) -> Result<String, AppError> {
    run(
        app,
        S7forgeArgs::new("app-installation-path").app_id(app_id),
    )
    .await
}

pub async fn steam_library_paths(app: &AppHandle) -> Result<Vec<String>, AppError> {
    run(app, S7forgeArgs::new("steam-library-paths")).await
}
