use super::NexusApiKey;
use super::client::Nexus;
use super::link::NxmLink;
use crate::error::AppError;

#[tauri::command(rename_all = "snake_case")]
pub async fn nexus_download_url(
    api_key: NexusApiKey,
    domain: String,
    mod_id: u32,
    file_id: u32,
    key: Option<String>,
    expires: Option<i64>,
) -> Result<String, AppError> {
    let link = NxmLink {
        domain,
        mod_id,
        file_id,
        key,
        expires,
    };
    Nexus::new(api_key)?.download_url(&link).await
}
