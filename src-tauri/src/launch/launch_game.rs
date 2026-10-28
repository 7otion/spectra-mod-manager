use std::path::PathBuf;

use tauri::AppHandle;

use super::Watcher;
use crate::blocking;
use crate::error::AppError;
use crate::games::{self, LaunchMod};
use crate::library::mods_folder::ModsFolder;

#[tauri::command(rename_all = "snake_case")]
pub async fn launch_game(
    app: AppHandle,
    app_id: u32,
    install_path: PathBuf,
    mods: Vec<LaunchMod>,
    save: Option<String>,
) -> Result<(), AppError> {
    let game = games::find(app_id)?;
    let mods_folder = ModsFolder::of(&app, game).await?;
    let mods: Vec<LaunchMod> = mods
        .into_iter()
        .map(|item| LaunchMod {
            folder: mods_folder.resolve(&item.folder),
            ..item
        })
        .collect();
    blocking::run(move || game.launch(&install_path, &mods, save.as_deref())).await?;
    Watcher::start(app, app_id, game.process_name(), true);
    Ok(())
}
