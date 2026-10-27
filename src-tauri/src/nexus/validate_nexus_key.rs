use crate::error::AppError;

use super::{NexusAccount, validate};

#[tauri::command(rename_all = "snake_case")]
pub async fn validate_nexus_key(api_key: String) -> Result<NexusAccount, AppError> {
    validate(&api_key).await
}
