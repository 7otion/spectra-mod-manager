use std::path::{Path, PathBuf};

use serde::Serialize;
use tauri::AppHandle;

use super::mods_folder::ModsFolder;
use crate::blocking;
use crate::error::AppError;
use crate::games;
use crate::s7forge::workshop;

#[derive(Default, Serialize)]
pub struct RemovedMods {
    unsubscribed: Vec<u64>,
    trashed: Vec<PathBuf>,
    failures: Vec<String>,
}

#[tauri::command(rename_all = "snake_case")]
pub async fn remove_mods(
    app: AppHandle,
    app_id: u32,
    item_ids: Vec<u64>,
    folders: Vec<PathBuf>,
) -> Result<RemovedMods, AppError> {
    let game = games::find(app_id)?;
    let mods_folder = ModsFolder::of(&app, game).await?;
    let mut removed = RemovedMods::default();
    match workshop::unsubscribe(&app, app_id, &item_ids).await {
        Ok(results) => {
            for result in results {
                if result.success {
                    removed.unsubscribed.push(result.item_id);
                    continue;
                }
                let reason = result.error.unwrap_or_else(|| "unknown error".to_owned());
                removed
                    .failures
                    .push(format!("Workshop item {}: {reason}", result.item_id));
            }
        }
        Err(error) => {
            for item_id in &item_ids {
                removed
                    .failures
                    .push(format!("Workshop item {item_id}: {error}"));
            }
        }
    }
    blocking::run(move || {
        let mut trashable = Vec::with_capacity(folders.len());
        for folder in folders {
            match mod_folder(&mods_folder, &folder) {
                Ok(canonical) => trashable.push((folder, canonical)),
                Err(error) => removed.fail(&folder, error),
            }
        }
        removed.trash(trashable);
        Ok(removed)
    })
    .await
}

impl RemovedMods {
    fn trash(&mut self, folders: Vec<(PathBuf, PathBuf)>) {
        if folders.is_empty() {
            return;
        }
        match trash::delete_all(folders.iter().map(|(_, canonical)| canonical)) {
            Ok(()) => {
                self.trashed
                    .extend(folders.into_iter().map(|(folder, _)| folder));
                return;
            }
            Err(error) => tracing::debug!("trashing the folders together failed: {error}"),
        }
        for (folder, canonical) in folders {
            if !canonical.exists() {
                self.trashed.push(folder);
                continue;
            }
            match trash::delete(&canonical) {
                Ok(()) => self.trashed.push(folder),
                Err(error) => self.fail(&folder, error.into()),
            }
        }
    }

    fn fail(&mut self, folder: &Path, error: AppError) {
        self.failures.push(format!("{}: {error}", folder.display()));
    }
}

fn mod_folder(mods_folder: &ModsFolder, folder: &Path) -> Result<PathBuf, AppError> {
    let folder = mods_folder.resolve(folder).canonicalize()?;
    if !mods_folder.holds(&folder)? {
        return Err(AppError::Custom(
            "isn't a mod folder inside the mods folder".to_owned(),
        ));
    }
    Ok(folder)
}
