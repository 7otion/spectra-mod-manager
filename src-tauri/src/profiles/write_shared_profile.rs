use std::path::PathBuf;

use super::SharedProfile;
use crate::blocking;
use crate::error::AppError;

#[tauri::command(rename_all = "snake_case")]
pub async fn write_shared_profile(
    destination: PathBuf,
    profile: SharedProfile,
) -> Result<(), AppError> {
    blocking::run(move || profile.write(&destination)).await
}
