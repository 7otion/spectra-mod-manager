use std::path::PathBuf;

use tauri::{AppHandle, State};

use super::Downloads;
use crate::error::AppError;

#[tauri::command(rename_all = "snake_case")]
pub fn start_download(
    app: AppHandle,
    downloads: State<'_, Downloads>,
    id: i64,
    url: String,
    target: PathBuf,
    resume: bool,
) -> Result<(), AppError> {
    downloads.begin(app, id, url, target, resume)
}
