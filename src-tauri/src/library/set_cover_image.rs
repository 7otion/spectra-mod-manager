use std::fs;
use std::path::{Path, PathBuf};

use tauri::{AppHandle, Manager};

use crate::blocking;
use crate::error::AppError;
use crate::paths::extension_of;
use crate::time::millis_now;

#[tauri::command(rename_all = "snake_case")]
pub async fn set_cover_image(
    app: AppHandle,
    mod_id: i64,
    source: PathBuf,
) -> Result<PathBuf, AppError> {
    let folder = app.path().app_data_dir()?.join("covers");
    blocking::run(move || {
        fs::create_dir_all(&folder)?;
        let extension = extension_of(&source)
            .ok_or_else(|| AppError::Custom("The image has no file extension.".to_owned()))?;
        let previous = previous_covers(&folder, mod_id)?;
        let chosen = source.canonicalize()?;
        for cover in &previous {
            if cover.canonicalize()? == chosen {
                return Ok(cover.clone());
            }
        }
        if !previous.is_empty() {
            trash::delete_all(&previous)?;
        }
        let cover = folder.join(format!("{mod_id}-{}.{extension}", millis_now()));
        fs::copy(&source, &cover)?;
        Ok(cover)
    })
    .await
}

fn previous_covers(folder: &Path, mod_id: i64) -> Result<Vec<PathBuf>, AppError> {
    let bare = mod_id.to_string();
    let stamped = format!("{mod_id}-");
    let mut covers = Vec::new();
    for entry in fs::read_dir(folder)? {
        let file = entry?.path();
        let stem = file
            .file_stem()
            .map(|stem| stem.to_string_lossy().into_owned())
            .unwrap_or_default();
        if stem == bare || stem.starts_with(&stamped) {
            covers.push(file);
        }
    }
    Ok(covers)
}
