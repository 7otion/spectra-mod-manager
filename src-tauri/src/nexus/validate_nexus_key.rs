use super::client::Nexus;
use super::{NexusAccount, NexusApiKey};
use crate::error::AppError;

#[tauri::command(rename_all = "snake_case")]
pub async fn validate_nexus_key(api_key: NexusApiKey) -> Result<Option<NexusAccount>, AppError> {
    Nexus::new(api_key)?.validate().await
}
