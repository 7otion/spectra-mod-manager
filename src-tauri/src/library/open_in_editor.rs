use std::path::PathBuf;
use std::process::Command;

use tauri::AppHandle;

use super::mods_folder::ModsFolder;
use crate::blocking;
use crate::error::AppError;
use crate::games;
use crate::process::spawn_detached;
use crate::settings;

#[tauri::command(rename_all = "snake_case")]
pub async fn open_in_editor(app: AppHandle, app_id: u32, folder: PathBuf) -> Result<(), AppError> {
    let game = games::find(app_id)?;
    let editor = game
        .editor()
        .ok_or_else(|| AppError::Custom("This game has no editor.".to_owned()))?;
    let program = settings::editor_path(&app, editor.id)
        .await?
        .ok_or_else(|| {
            AppError::Custom(format!("Set the {} path in Settings first.", editor.name))
        })?;
    let folder = ModsFolder::of(&app, game).await?.resolve(&folder);
    blocking::run(move || {
        let file = game.editor_file(&folder)?;
        let mut command = Command::new(program);
        command.arg(file);
        spawn_detached(&mut command)
    })
    .await
}
