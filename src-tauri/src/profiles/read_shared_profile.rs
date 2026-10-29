use std::path::PathBuf;

use super::SharedProfile;
use crate::blocking;
use crate::error::AppError;

#[tauri::command(rename_all = "snake_case")]
pub async fn read_shared_profile(path: PathBuf) -> Result<SharedProfile, AppError> {
    blocking::run(move || SharedProfile::read(&path)).await
}
