use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use serde::Serialize;
use tauri::{AppHandle, Manager};

use crate::error::AppError;
use crate::games;
use crate::schemas::SchemaFiles;

use super::{IndexedMods, KeyTexts, ModIndexes, ProfileMod, RecordIndex};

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
    tauri::async_runtime::spawn_blocking(move || {
        let indexes = app.state::<ModIndexes>();
        let listed = indexes.read(&app, app_id, |index| keys_of(&mods, &folder, index))?;
        if listed.is_empty() {
            return Ok(RecordTree { tables: Vec::new() });
        }
        let schema = SchemaFiles::installed_path(&app, app_id)?;
        let mut texts = KeyTexts::default();
        for fragment in games::find(app_id)?.decode_records(&folder, schema.as_deref())? {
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
    .map_err(|error| AppError::Custom(error.to_string()))?
}

fn keys_of(mods: &[ProfileMod], folder: &Path, index: &IndexedMods) -> Vec<ListedKey> {
    let Some(position) = mods.iter().position(|item| item.folder == folder) else {
        return Vec::new();
    };
    let Some(own) = index.get(folder) else {
        return Vec::new();
    };
    let wanted: HashSet<(&str, u64)> = own
        .index
        .records
        .iter()
        .flat_map(|fragment| {
            fragment
                .keys
                .iter()
                .map(move |key_hash| (fragment.table.as_str(), *key_hash))
        })
        .collect();
    let records = RecordIndex::of_keys(mods, index, &wanted);
    records
        .contested()
        .filter_map(|(table, key_hash, carriers)| {
            let winner = &carriers[0];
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
                table: table.to_owned(),
                key_hash,
                is_winner,
                carriers: carriers
                    .iter()
                    .enumerate()
                    .map(|(at, carrier)| KeyCarrier {
                        mod_id: mods[carrier.position].mod_id,
                        fragment: carrier.fragment.name().to_owned(),
                        is_winner: at == 0,
                        is_identical: carrier.row_hash == winner.row_hash,
                    })
                    .collect(),
            })
        })
        .collect()
}
