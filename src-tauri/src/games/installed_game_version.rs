use std::path::PathBuf;

use crate::blocking;
use crate::error::AppError;
use crate::games;

#[tauri::command(rename_all = "snake_case")]
pub async fn installed_game_version(
    app_id: u32,
    install_path: PathBuf,
) -> Result<Option<String>, AppError> {
    let game = games::find(app_id)?;
    blocking::run(move || Ok(game.installed_version(&install_path))).await
}
