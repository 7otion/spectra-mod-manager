use std::fs;
use std::path::PathBuf;

use tauri::AppHandle;

use super::{LanguagePack, languages_folder};
use crate::blocking;
use crate::error::AppError;

#[tauri::command(rename_all = "snake_case")]
pub async fn install_language_pack(app: AppHandle, path: PathBuf) -> Result<(), AppError> {
    blocking::run(move || {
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
    })
    .await
}
