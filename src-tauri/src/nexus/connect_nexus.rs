use std::time::Duration;

use tauri::AppHandle;

use super::client::Nexus;
use super::key_store::NexusKeyStore;
use super::sso::SsoSession;
use super::{NexusAccount, NexusApiKey};
use crate::blocking;
use crate::error::AppError;

const APPROVAL_TIMEOUT: Duration = Duration::from_secs(300);

#[tauri::command(rename_all = "snake_case")]
pub async fn connect_nexus(app: AppHandle) -> Result<NexusAccount, AppError> {
    let session = SsoSession::new(app);
    let api_key = tokio::time::timeout(APPROVAL_TIMEOUT, session.api_key())
        .await
        .map_err(|_| {
            AppError::Custom("Nexus Mods didn't approve within five minutes.".to_owned())
        })??;
    let api_key = NexusApiKey::try_from(api_key)?;
    let account = Nexus::new(&api_key)?.validate().await?.ok_or_else(|| {
        AppError::Custom("Nexus Mods rejected the key it just issued.".to_owned())
    })?;
    blocking::run(move || NexusKeyStore::save(&api_key)).await?;
    Ok(account)
}
