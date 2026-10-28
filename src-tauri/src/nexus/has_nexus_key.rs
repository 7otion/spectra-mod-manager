use super::key_store::NexusKeyStore;
use crate::blocking;
use crate::error::AppError;

#[tauri::command(rename_all = "snake_case")]
pub async fn has_nexus_key() -> Result<bool, AppError> {
    blocking::run(|| Ok(NexusKeyStore::load()?.is_some())).await
}
