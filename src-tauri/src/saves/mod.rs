use std::path::PathBuf;

use tauri::{AppHandle, Manager};

use crate::error::AppError;
use crate::games::{self, GameSupport};

pub mod delete_save;
pub mod list_saves;

pub fn saves_folder(
    app: &AppHandle,
    app_id: u32,
) -> Result<(&'static dyn GameSupport, PathBuf), AppError> {
    let game = games::find(app_id)?;
    let roaming = app.path().data_dir()?;
    Ok((game, game.saves_folder(&roaming)))
}
