use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use rayon::prelude::*;
use serde::Serialize;
use tauri::{AppHandle, Manager};

use crate::blocking;
use crate::error::AppError;
use crate::games;
use crate::library::mods_folder::ModsFolder;
use crate::schemas::SchemaFiles;

use super::library::{Profile, Supersession};
use super::{KeyTexts, ModIndexes, ProfileMod};

#[derive(Serialize)]
pub struct SupersededBy {
    mod_id: i64,
    table: String,
    key: String,
    key_hash: String,
}

#[derive(Serialize)]
pub struct ConflictFile {
    path: String,
    superseded_by: Option<SupersededBy>,
}

#[tauri::command(rename_all = "snake_case")]
pub async fn conflict_files(
    app: AppHandle,
    app_id: u32,
    mods: Vec<ProfileMod>,
    folder: PathBuf,
    rival: PathBuf,
) -> Result<Vec<ConflictFile>, AppError> {
    let game = games::find(app_id)?;
    let mods_folder = ModsFolder::of(&app, game).await?;
    blocking::run(move || {
        let indexes = app.state::<ModIndexes>();
        let (shared, superseded): (Vec<String>, HashMap<String, Supersession>) =
            indexes.read(&app, app_id, |library| {
                let (Some(own_entry), Some(rival_entry)) =
                    (library.entry(&folder), library.entry(&rival))
                else {
                    return (Vec::new(), HashMap::new());
                };
                let shared: Vec<&str> = own_entry.shared_files(rival_entry);
                if shared.is_empty() {
                    return (Vec::new(), HashMap::new());
                }
                let profile = Profile::new(library, &mods);
                let collisions: Vec<usize> = shared
                    .iter()
                    .filter_map(|path| library.shared_path(path))
                    .collect();
                let superseded = profile.supersessions(&collisions);
                (shared.into_iter().map(str::to_owned).collect(), superseded)
            })?;
        let schema = SchemaFiles::installed_path(&app, app_id)?;
        let mut rows: HashMap<(usize, &str), HashSet<(usize, u64)>> = HashMap::new();
        for entry in superseded.values() {
            rows.entry((entry.winner, entry.fragment.as_str()))
                .or_default()
                .insert((entry.row as usize, entry.key_hash));
        }
        let decoded: Vec<_> = rows
            .into_par_iter()
            .filter_map(|((winner, fragment), rows)| {
                let decoded = game
                    .decode_fragment(
                        &mods_folder.resolve(&mods[winner].folder),
                        fragment,
                        schema.as_deref(),
                    )
                    .ok()
                    .flatten()?;
                Some((decoded, rows))
            })
            .collect();
        let mut texts = KeyTexts::default();
        for (fragment, rows) in &decoded {
            for (row, key_hash) in rows {
                if let Some(row) = fragment.find_row(*row, *key_hash) {
                    texts.insert(fragment, row);
                }
            }
        }
        Ok(shared
            .into_iter()
            .map(|path| {
                let superseded_by = superseded.get(&path).map(|entry| SupersededBy {
                    mod_id: mods[entry.winner].mod_id,
                    table: entry.table.clone(),
                    key: texts.text(&entry.table, entry.key_hash),
                    key_hash: entry.key_hash.to_string(),
                });
                ConflictFile {
                    path,
                    superseded_by,
                }
            })
            .collect())
    })
    .await
}
