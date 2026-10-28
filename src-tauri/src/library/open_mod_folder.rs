use std::path::PathBuf;

use tauri::AppHandle;
use tauri_plugin_opener::OpenerExt;

use super::mods_folder::ModsFolder;
use crate::blocking;
use crate::error::AppError;
use crate::games;

#[tauri::command(rename_all = "snake_case")]
pub async fn open_mod_folder(app: AppHandle, app_id: u32, folder: PathBuf) -> Result<(), AppError> {
    let folder = ModsFolder::of(&app, games::find(app_id)?)
        .await?
        .resolve(&folder);
    blocking::run(move || {
        if !folder.is_dir() {
            return Err(AppError::Custom(format!(
                "{} doesn't exist.",
                folder.display()
            )));
        }
        app.opener()
            .open_path(folder.to_string_lossy(), None::<&str>)?;
        Ok(())
    })
    .await
}
