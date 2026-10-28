use super::client::Nexus;
use super::key_store::NexusKeyStore;
use super::{NexusAccount, NexusApiKey};
use crate::blocking;
use crate::error::AppError;

#[tauri::command(rename_all = "snake_case")]
pub async fn adopt_nexus_key(api_key: NexusApiKey) -> Result<Option<NexusAccount>, AppError> {
    let Some(account) = Nexus::new(&api_key)?.validate().await? else {
        return Ok(None);
    };
    blocking::run(move || NexusKeyStore::save(&api_key)).await?;
    Ok(Some(account))
}
