use std::path::PathBuf;

use super::LanguagePack;
use crate::error::AppError;

#[tauri::command(async, rename_all = "snake_case")]
pub fn read_language_file(path: PathBuf) -> Result<serde_json::Value, AppError> {
    Ok(LanguagePack::read(&path)?.table)
}
