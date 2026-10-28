use std::path::PathBuf;
use std::process::Command;

use tauri::AppHandle;

use crate::error::AppError;
use crate::process::spawn_detached;
use crate::settings;

#[tauri::command(rename_all = "snake_case")]
pub async fn open_in_rpfm(app: AppHandle, pack: PathBuf) -> Result<(), AppError> {
    let rpfm = settings::rpfm_path(&app)
        .await?
        .ok_or_else(|| AppError::Custom("Set the RPFM path in Settings first.".to_owned()))?;
    let mut command = Command::new(rpfm);
    command.arg(pack);
    spawn_detached(&mut command)
}
