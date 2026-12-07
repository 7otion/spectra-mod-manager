use super::client::Nexus;
use super::link::NxmLink;
use crate::error::AppError;
use crate::retries::Retries;

#[tauri::command(rename_all = "snake_case")]
pub async fn nexus_download_url(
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
    let nexus = Nexus::connected().await?;
    let mut retries = Retries::default();
    loop {
        let error = match nexus.download_url(&link).await {
            Ok(url) => return Ok(url),
            Err(error) => error,
        };
        let Some(wait) = retries.next_wait(&error) else {
            return Err(error);
        };
        tracing::debug!("getting the download link failed, trying again: {error}");
        tokio::time::sleep(wait).await;
    }
}
