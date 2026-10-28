use tauri::AppHandle;

use super::Watcher;
use crate::error::AppError;
use crate::games;
use crate::process::is_running;

#[tauri::command(rename_all = "snake_case")]
pub async fn watch_game(app: AppHandle, app_id: u32) -> Result<bool, AppError> {
    let game = games::find(app_id)?;
    let process_name = game.process_name();
    let running = tauri::async_runtime::spawn_blocking(move || is_running(process_name)).await??;
    if running {
        Watcher::start(app, app_id, process_name, false);
    }
    Ok(running)
}
