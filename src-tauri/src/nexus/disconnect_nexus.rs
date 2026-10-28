use super::key_store::NexusKeyStore;
use crate::blocking;
use crate::error::AppError;

#[tauri::command(rename_all = "snake_case")]
pub async fn disconnect_nexus() -> Result<(), AppError> {
    blocking::run(NexusKeyStore::remove).await
}
