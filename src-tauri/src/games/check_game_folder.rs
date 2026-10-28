use std::path::PathBuf;

use crate::blocking;
use crate::error::AppError;

#[tauri::command(rename_all = "snake_case")]
pub async fn check_game_folder(app_id: u32, path: PathBuf) -> Result<(), AppError> {
    let game = super::find(app_id)?;
    let holds_game = {
        let path = path.clone();
        blocking::run(move || Ok(game.holds_game(&path))).await?
    };
    if holds_game {
        return Ok(());
    }
    let info = game.info();
    Err(AppError::Custom(format!(
        "{} isn't a {}: {} folder.",
        path.display(),
        info.series,
        info.title
    )))
}
