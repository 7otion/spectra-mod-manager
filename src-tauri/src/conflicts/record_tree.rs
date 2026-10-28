use std::collections::HashMap;
use std::path::{Path, PathBuf};

use serde::Serialize;
use tauri::{AppHandle, Manager};

use crate::blocking;
use crate::error::AppError;
use crate::games;
use crate::library::mods_folder::ModsFolder;
use crate::schemas::SchemaFiles;

use super::library::{LibraryIndex, Profile};
use super::{KeyTexts, ModIndexes, ProfileMod};

#[derive(Serialize)]
pub struct KeyCarrier {
    mod_id: i64,
    fragment: String,
    is_winner: bool,
    is_identical: bool,
}

#[derive(Serialize)]
pub struct KeyNode {
    key: String,
    key_hash: String,
    is_winner: bool,
    carriers: Vec<KeyCarrier>,
}

#[derive(Serialize)]
pub struct TableNode {
    table: String,
    keys: Vec<KeyNode>,
}

#[derive(Serialize)]
pub struct RecordTree {
    tables: Vec<TableNode>,
}

struct ListedKey {
    table: String,
    key_hash: u64,
    is_winner: bool,
    carriers: Vec<KeyCarrier>,
}

#[tauri::command(rename_all = "snake_case")]
pub async fn record_tree(
    app: AppHandle,
    app_id: u32,
    mods: Vec<ProfileMod>,
    folder: PathBuf,
) -> Result<RecordTree, AppError> {
    let game = games::find(app_id)?;
    let mods_folder = ModsFolder::of(&app, game).await?;
    blocking::run(move || {
        let indexes = app.state::<ModIndexes>();
        let listed = indexes.read(&app, app_id, |library| keys_of(&mods, &folder, library))?;
        if listed.is_empty() {
            return Ok(RecordTree { tables: Vec::new() });
        }
        let schema = SchemaFiles::installed_path(&app, app_id)?;
        let mut texts = KeyTexts::default();
        for fragment in game.decode_records(&mods_folder.resolve(&folder), schema.as_deref())? {
            texts.insert_all(&fragment);
        }
        let mut tables: HashMap<String, Vec<KeyNode>> = HashMap::new();
        for listed in listed {
            tables
                .entry(listed.table.clone())
                .or_default()
                .push(KeyNode {
                    key: texts.text(&listed.table, listed.key_hash),
                    key_hash: listed.key_hash.to_string(),
                    is_winner: listed.is_winner,
                    carriers: listed.carriers,
                });
        }
        let mut tables: Vec<TableNode> = tables
            .into_iter()
            .map(|(table, mut keys)| {
                keys.sort_by(|a, b| a.key.cmp(&b.key));
                TableNode { table, keys }
            })
            .collect();
        tables.sort_by(|a, b| a.table.cmp(&b.table));
        Ok(RecordTree { tables })
    })
    .await
}

fn keys_of(mods: &[ProfileMod], folder: &Path, library: &LibraryIndex) -> Vec<ListedKey> {
    let profile = Profile::new(library, mods);
    let Some(id) = library.id(folder) else {
        return Vec::new();
    };
    let Some(position) = profile.position_of(id) else {
        return Vec::new();
    };
    library
        .keys_of(id)
        .filter_map(|key| {
            let carriers = profile.carriers(key);
            if !carriers
                .iter()
                .any(|carrier| carrier.position != carriers[0].position)
            {
                return None;
            }
            let winner = carriers[0];
            let is_winner = winner.position == position;
            let is_listed = if is_winner {
                carriers.iter().any(|carrier| {
                    carrier.position != position && carrier.row_hash != winner.row_hash
                })
            } else {
                carriers.iter().any(|carrier| {
                    carrier.position == position && carrier.row_hash != winner.row_hash
                })
            };
            if !is_listed {
                return None;
            }
            Some(ListedKey {
                table: key.table.clone(),
                key_hash: key.key_hash,
                is_winner,
                carriers: carriers
                    .iter()
                    .enumerate()
                    .map(|(at, carrier)| KeyCarrier {
                        mod_id: profile.mod_id(carrier.position),
                        fragment: carrier.fragment.name().to_owned(),
                        is_winner: at == 0,
                        is_identical: carrier.row_hash == winner.row_hash,
                    })
                    .collect(),
            })
        })
        .collect()
}
