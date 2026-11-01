use std::cmp::Reverse;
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
use super::resolutions::{Resolution, Resolutions, Status};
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
    status: Status,
}

#[tauri::command(rename_all = "snake_case")]
pub async fn conflict_files(
    app: AppHandle,
    app_id: u32,
    mods: Vec<ProfileMod>,
    folder: PathBuf,
    rival: PathBuf,
    resolutions: Vec<Resolution>,
) -> Result<Vec<ConflictFile>, AppError> {
    let game = games::find(app_id)?;
    let mods_folder = ModsFolder::of(&app, game).await?;
    blocking::run(move || {
        let indexes = app.state::<ModIndexes>();
        let (shared, superseded): (Vec<(String, Status)>, HashMap<String, Supersession>) = indexes
            .read(&app, app_id, |library| {
                let (Some(own_id), Some(rival_id)) = (library.id(&folder), library.id(&rival))
                else {
                    return (Vec::new(), HashMap::new());
                };
                let shared: Vec<(&str, Option<usize>)> = library
                    .indexed(own_id)
                    .shared_files(library.indexed(rival_id))
                    .into_iter()
                    .map(|path| (path, library.shared_path(path)))
                    .collect();
                if shared.is_empty() {
                    return (Vec::new(), HashMap::new());
                }
                let profile = Profile::new(library, &mods);
                let collisions: Vec<usize> =
                    shared.iter().filter_map(|(_, index)| *index).collect();
                let superseded = profile.supersessions(&collisions);
                let sides = profile
                    .position_of(own_id)
                    .zip(profile.position_of(rival_id))
                    .map(|(own, other)| {
                        let mut sides = [(own, own_id), (other, rival_id)];
                        sides.sort_by_key(|(position, _)| Reverse(*position));
                        sides
                    });
                let mut resolutions = Resolutions::new(resolutions);
                let shared = shared
                    .into_iter()
                    .map(|(path, index)| {
                        let status = match (sides, index) {
                            _ if superseded.contains_key(path) => Status::Live,
                            (Some([(winner, winner_id), (loser, loser_id)]), Some(index)) => {
                                resolutions.file(
                                    profile.mod_id(winner),
                                    profile.mod_id(loser),
                                    path,
                                    library.file_fingerprint(index, winner_id, loser_id),
                                )
                            }
                            _ => Status::Live,
                        };
                        (path.to_owned(), status)
                    })
                    .collect();
                (shared, superseded)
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
            .map(|(path, status)| {
                let superseded_by = superseded.get(&path).map(|entry| SupersededBy {
                    mod_id: mods[entry.winner].mod_id,
                    table: entry.table.clone(),
                    key: texts.text(&entry.table, entry.key_hash),
                    key_hash: entry.key_hash.to_string(),
                });
                ConflictFile {
                    path,
                    superseded_by,
                    status,
                }
            })
            .collect())
    })
    .await
}
