use std::collections::HashMap;
use std::path::PathBuf;

use tauri::AppHandle;

use super::{SaveFileName, SavesFolder};
use crate::blocking;
use crate::error::AppError;
use crate::games::{self, SaveReading};

#[tauri::command(rename_all = "snake_case")]
pub async fn read_save_slow_extra(
    app: AppHandle,
    app_id: u32,
    install_path: PathBuf,
    file_name: SaveFileName,
) -> Result<serde_json::Value, AppError> {
    let game = games::find(app_id)?;
    let path = SavesFolder::of(&app, app_id)?.save_path(&file_name)?;
    let cache = SavesFolder::cache(&app, app_id)?;
    blocking::run(move || {
        let reading = SaveReading {
            install_path: &install_path,
            cache: &cache,
            schema: None,
            mod_folders: &HashMap::new(),
        };
        game.read_save_slow_extra(&reading, &path)
    })
    .await
}
