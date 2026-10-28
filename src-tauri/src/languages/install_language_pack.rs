use std::fs;
use std::path::PathBuf;

use tauri::AppHandle;

use super::{LanguagePack, languages_folder};
use crate::error::AppError;

#[tauri::command(async, rename_all = "snake_case")]
pub fn install_language_pack(app: AppHandle, path: PathBuf) -> Result<(), AppError> {
    let pack = LanguagePack::read(&path)?;
    let installed = languages_folder(&app)?.join(pack.file_name());
    if installed.exists() {
        if installed.canonicalize()? == path.canonicalize()? {
            return Ok(());
        }
        trash::delete(&installed)?;
    }
    fs::copy(&path, &installed)?;
    Ok(())
}
