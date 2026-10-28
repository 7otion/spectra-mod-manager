use std::path::PathBuf;

use super::LanguagePack;
use crate::blocking;
use crate::error::AppError;

#[tauri::command(rename_all = "snake_case")]
pub async fn read_language_file(path: PathBuf) -> Result<serde_json::Value, AppError> {
    blocking::run(move || Ok(LanguagePack::read(&path)?.table)).await
}
