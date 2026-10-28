use std::path::PathBuf;

use tauri::State;

use super::{Downloads, Transfer};
use crate::error::AppError;

#[tauri::command(rename_all = "snake_case")]
pub async fn discard_download_file(
    downloads: State<'_, Downloads>,
    target: PathBuf,
) -> Result<(), AppError> {
    downloads.stop_writing(&target).await;
    tauri::async_runtime::spawn_blocking(move || {
        for path in [Transfer::part_path(&target), target] {
            if path.exists() {
                trash::delete(&path)?;
            }
        }
        Ok(())
    })
    .await?
}
