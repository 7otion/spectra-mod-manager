use tauri::AppHandle;

use crate::error::AppError;

use super::SchemaFiles;

#[tauri::command(rename_all = "snake_case")]
pub async fn check_schema_update(app: AppHandle, app_id: u32) -> Result<bool, AppError> {
    let files = SchemaFiles::required(&app, app_id)?;
    let Some(installed) = files.installed() else {
        return Ok(false);
    };
    let Some(etag) = installed.etag else {
        return Ok(true);
    };
    let client = super::client()?;
    let response = client
        .head(files.url())
        .header(reqwest::header::IF_NONE_MATCH, &etag)
        .send()
        .await?;
    if response.status() == reqwest::StatusCode::NOT_MODIFIED {
        return Ok(false);
    }
    let response = response.error_for_status()?;
    let latest = response
        .headers()
        .get(reqwest::header::ETAG)
        .and_then(|value| value.to_str().ok());
    Ok(latest != Some(etag.as_str()))
}
