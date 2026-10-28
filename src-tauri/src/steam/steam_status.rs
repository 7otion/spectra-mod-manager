use futures_util::join;
use serde::Serialize;
use tauri::AppHandle;

use crate::error::AppError;
use crate::process::is_running;
use crate::s7forge;

#[derive(Serialize)]
pub struct SteamStatus {
    is_installed: bool,
    is_running: bool,
}

#[tauri::command(rename_all = "snake_case")]
pub async fn steam_status(app: AppHandle) -> Result<SteamStatus, AppError> {
    let (libraries, is_running) = join!(
        s7forge::steam::steam_library_paths(&app),
        tauri::async_runtime::spawn_blocking(|| is_running(steam_process())),
    );
    let libraries = libraries
        .inspect_err(|error| tracing::debug!("no Steam libraries: {error}"))
        .unwrap_or_default();
    Ok(SteamStatus {
        is_installed: !libraries.is_empty(),
        is_running: is_running??,
    })
}

#[cfg(windows)]
fn steam_process() -> &'static str {
    "steam.exe"
}

#[cfg(not(windows))]
fn steam_process() -> &'static str {
    unimplemented!("naming the Steam process on this platform")
}
