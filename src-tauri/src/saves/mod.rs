use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use serde::Deserialize;
use tauri::{AppHandle, Manager};

use crate::error::AppError;
use crate::games;
use crate::paths::has_extension;

pub mod delete_save;
pub mod list_saves;
pub mod open_saves_folder;
pub mod read_save_slow_extra;
pub mod read_saves;

const CACHE_FOLDER: &str = "saves";

#[derive(Deserialize)]
#[serde(try_from = "String")]
pub struct SaveFileName(String);

pub struct SavesFolder {
    path: PathBuf,
    extension: &'static str,
}

impl SavesFolder {
    pub fn of(app: &AppHandle, app_id: u32) -> Result<Self, AppError> {
        let game = games::find(app_id)?;
        let roaming = app.path().data_dir()?;
        Ok(Self {
            path: game.saves_folder(&roaming),
            extension: game.save_extension(),
        })
    }

    fn cache(app: &AppHandle, app_id: u32) -> Result<PathBuf, AppError> {
        Ok(app
            .path()
            .app_cache_dir()?
            .join(CACHE_FOLDER)
            .join(app_id.to_string()))
    }

    fn holds_save(&self, file: &Path) -> bool {
        has_extension(file, self.extension)
    }

    fn save_path(&self, name: &SaveFileName) -> Result<PathBuf, AppError> {
        if !self.holds_save(Path::new(&name.0)) {
            return Err(SaveFileName::rejected(&name.0));
        }
        Ok(self.path.join(&name.0))
    }
}

impl SaveFileName {
    fn rejected(name: &str) -> AppError {
        AppError::Custom(format!("{name} isn't a save file name."))
    }
}

impl TryFrom<String> for SaveFileName {
    type Error = AppError;

    fn try_from(name: String) -> Result<Self, AppError> {
        if Path::new(&name).file_name() != Some(OsStr::new(&name)) {
            return Err(Self::rejected(&name));
        }
        Ok(Self(name))
    }
}
