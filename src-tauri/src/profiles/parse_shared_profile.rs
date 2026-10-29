use super::SharedProfile;
use crate::error::AppError;

#[tauri::command(rename_all = "snake_case")]
pub async fn parse_shared_profile(text: String) -> Result<SharedProfile, AppError> {
    SharedProfile::parse(&text)
}
