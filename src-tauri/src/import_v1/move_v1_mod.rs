use std::fs;
use std::path::{Path, PathBuf};

use tauri::AppHandle;

use crate::error::AppError;
use crate::games::{self, GameSupport};
use crate::library::mods_folder::ModsFolder;

struct V1Move {
    game: &'static dyn GameSupport,
    mods_folder: ModsFolder,
    folder: PathBuf,
    name: String,
    entries: Vec<PathBuf>,
}

#[tauri::command(rename_all = "snake_case")]
pub async fn move_v1_mod(
    app: AppHandle,
    app_id: u32,
    folder: PathBuf,
    name: String,
    entries: Vec<PathBuf>,
) -> Result<Option<PathBuf>, AppError> {
    let game = games::find(app_id)?;
    let mods_folder = ModsFolder::of(&app, game).await?;
    let job = V1Move {
        game,
        mods_folder,
        folder,
        name,
        entries,
    };
    tauri::async_runtime::spawn_blocking(move || job.run()).await?
}

impl V1Move {
    fn run(&self) -> Result<Option<PathBuf>, AppError> {
        let is_usable = self
            .game
            .mod_info(&self.folder)
            .is_ok_and(|info| info.problem.is_none());
        if !is_usable {
            return Ok(None);
        }
        fs::create_dir_all(self.mods_folder.path())?;
        let destination = self.mods_folder.new_mod_folder(&self.name);
        fs::create_dir(&destination)?;
        for entry in &self.entries {
            let Some(file_name) = entry.file_name() else {
                continue;
            };
            Self::move_file(entry, &destination.join(file_name))?;
        }
        if self.folder.is_dir() {
            trash::delete(&self.folder)?;
        }
        Ok(Some(destination))
    }

    fn move_file(from: &Path, to: &Path) -> Result<(), AppError> {
        if fs::rename(from, to).is_ok() {
            return Ok(());
        }
        fs::copy(from, to)?;
        trash::delete(from)?;
        Ok(())
    }
}
