use std::collections::HashMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use crate::error::AppError;

use super::{IndexedMod, PackIndexes, is_identical};

#[derive(Deserialize)]
pub struct ProfileMod {
    mod_id: i64,
    folder: PathBuf,
}

#[derive(Serialize)]
pub struct Rival {
    mod_id: i64,
    files: u32,
}

#[derive(Serialize)]
pub struct ModConflicts {
    mod_id: i64,
    loses: Vec<Rival>,
    beats: Vec<Rival>,
}

#[tauri::command(rename_all = "snake_case")]
pub async fn profile_conflicts(
    app: AppHandle,
    app_id: u32,
    mods: Vec<ProfileMod>,
) -> Result<Vec<ModConflicts>, AppError> {
    tauri::async_runtime::spawn_blocking(move || {
        let indexes = app.state::<PackIndexes>();
        indexes.read(&app, app_id, |index| conflicts_of(&mods, &index.mods))
    })
    .await
    .map_err(|error| AppError::Custom(error.to_string()))?
}

fn conflicts_of(mods: &[ProfileMod], index: &HashMap<PathBuf, IndexedMod>) -> Vec<ModConflicts> {
    let entries: Vec<Option<&IndexedMod>> =
        mods.iter().map(|item| index.get(&item.folder)).collect();
    let mut owners: HashMap<&str, Vec<usize>> = HashMap::new();
    for (position, entry) in entries.iter().enumerate() {
        let Some(entry) = entry else { continue };
        for path in &entry.files {
            owners.entry(path.as_str()).or_default().push(position);
        }
    }
    let mut pairs: HashMap<(usize, usize), u32> = HashMap::new();
    for (path, positions) in owners {
        if positions.len() < 2 {
            continue;
        }
        for (i, earlier) in positions.iter().enumerate() {
            for later in &positions[i + 1..] {
                let (a, b) = (entries[*earlier].unwrap(), entries[*later].unwrap());
                if is_identical(a, b, path) {
                    continue;
                }
                *pairs.entry((*earlier, *later)).or_default() += 1;
            }
        }
    }
    let mut loses: Vec<Vec<Rival>> = (0..mods.len()).map(|_| Vec::new()).collect();
    let mut beats: Vec<Vec<Rival>> = (0..mods.len()).map(|_| Vec::new()).collect();
    for ((earlier, later), files) in pairs {
        loses[earlier].push(Rival {
            mod_id: mods[later].mod_id,
            files,
        });
        beats[later].push(Rival {
            mod_id: mods[earlier].mod_id,
            files,
        });
    }
    mods.iter()
        .enumerate()
        .filter_map(|(position, item)| {
            let mut loses = std::mem::take(&mut loses[position]);
            let mut beats = std::mem::take(&mut beats[position]);
            if loses.is_empty() && beats.is_empty() {
                return None;
            }
            loses.sort_by(|a, b| b.files.cmp(&a.files));
            beats.sort_by(|a, b| b.files.cmp(&a.files));
            Some(ModConflicts {
                mod_id: item.mod_id,
                loses,
                beats,
            })
        })
        .collect()
}
