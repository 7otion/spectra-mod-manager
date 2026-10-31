use std::collections::HashMap;
use std::path::PathBuf;

use serde::Serialize;
use tauri::AppHandle;

use super::{SaveFileName, SavesFolder};
use crate::blocking;
use crate::error::AppError;
use crate::games::{self, SaveDetails, SaveReading};
use crate::schemas::SchemaFiles;

#[derive(Serialize)]
pub struct ReadSave {
    file_name: String,
    details: Option<SaveDetails>,
    error: Option<String>,
}

#[tauri::command(rename_all = "snake_case")]
pub async fn read_saves(
    app: AppHandle,
    app_id: u32,
    install_path: PathBuf,
    file_names: Vec<SaveFileName>,
    mod_folders: HashMap<String, PathBuf>,
) -> Result<Vec<ReadSave>, AppError> {
    let game = games::find(app_id)?;
    let folder = SavesFolder::of(&app, app_id)?;
    let cache = SavesFolder::cache(&app, app_id)?;
    let schema = SchemaFiles::installed_path(&app, app_id)?;
    blocking::run(move || {
        let paths = file_names
            .iter()
            .map(|name| folder.save_path(name))
            .collect::<Result<Vec<_>, _>>()?;
        let reading = SaveReading {
            install_path: &install_path,
            cache: &cache,
            schema: schema.as_deref(),
            mod_folders: &mod_folders,
        };
        Ok(file_names
            .into_iter()
            .zip(game.read_saves(&reading, &paths))
            .map(|(name, result)| match result {
                Ok(details) => ReadSave {
                    file_name: name.0,
                    details: Some(details),
                    error: None,
                },
                Err(error) => ReadSave {
                    file_name: name.0,
                    details: None,
                    error: Some(error.to_string()),
                },
            })
            .collect())
    })
    .await
}
