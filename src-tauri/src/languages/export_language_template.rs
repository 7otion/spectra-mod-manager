use std::fs;
use std::path::PathBuf;

use crate::blocking;
use crate::error::AppError;

const ENGLISH: &str = include_str!("../../../src/lib/i18n/languages/en.toml");

#[tauri::command(rename_all = "snake_case")]
pub async fn export_language_template(destination: PathBuf) -> Result<(), AppError> {
    blocking::run(move || {
        if destination.exists() {
            trash::delete(&destination)?;
        }
        fs::write(&destination, ENGLISH)?;
        Ok(())
    })
    .await
}
