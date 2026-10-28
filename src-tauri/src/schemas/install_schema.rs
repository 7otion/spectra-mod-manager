use std::io::Write;

use serde::Serialize;
use tauri::{AppHandle, Emitter};

use crate::error::AppError;
use crate::games;

use super::{InstalledSchema, SchemaFiles, now_unix};

const PROGRESS_EVENT: &str = "schema-download-progress";

#[derive(Clone, Serialize)]
struct DownloadProgress {
    received: u64,
    total: u64,
}

#[tauri::command(rename_all = "snake_case")]
pub async fn install_schema(app: AppHandle, app_id: u32) -> Result<InstalledSchema, AppError> {
    let game = games::find(app_id)?;
    let files = SchemaFiles::required(&app, app_id)?;
    std::fs::create_dir_all(files.folder())?;
    let client = super::client()?;
    let mut response = client.get(files.url()).send().await?.error_for_status()?;
    let etag = response
        .headers()
        .get(reqwest::header::ETAG)
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned);
    let total = response.content_length().unwrap_or(0);
    let staging = files.staging();
    let mut file = std::fs::File::create(&staging)?;
    let mut received = 0u64;
    while let Some(chunk) = response.chunk().await? {
        file.write_all(&chunk)?;
        received += chunk.len() as u64;
        let _ = app.emit(PROGRESS_EVENT, DownloadProgress { received, total });
    }
    drop(file);
    if total != 0 && received != total {
        std::fs::remove_file(&staging)?;
        return Err(AppError::Custom(format!(
            "{} arrived incomplete: {received} of {total} bytes.",
            files.name()
        )));
    }

    let parsed_path = staging.clone();
    let parsed = tauri::async_runtime::spawn_blocking(move || game.validate_schema(&parsed_path))
        .await
        .map_err(|error| AppError::Custom(error.to_string()))?;
    let tables = match parsed {
        Ok(tables) => tables,
        Err(error) => {
            std::fs::remove_file(&staging)?;
            return Err(AppError::Custom(format!(
                "This version of Spectra can't read the downloaded schema: {error}"
            )));
        }
    };

    let target = files.path();
    if target.exists() {
        trash::delete(&target)?;
    }
    std::fs::rename(&staging, &target)?;
    let installed = InstalledSchema {
        etag,
        downloaded_at: now_unix(),
        size_bytes: received,
    };
    files.record(&installed)?;
    tracing::info!(app_id, tables, bytes = received, "schema installed");
    Ok(installed)
}
