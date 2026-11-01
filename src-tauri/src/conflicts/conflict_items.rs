use std::collections::HashSet;
use std::path::PathBuf;

use serde::Deserialize;
use tauri::{AppHandle, Manager};

use crate::blocking;
use crate::error::AppError;

use super::library::{FolderId, LibraryIndex, PairScope, Profile};
use super::resolutions::{ConflictKind, ResolutionItem};
use super::{ModIndexes, ProfileMod};

#[derive(Deserialize)]
pub struct ItemFilter {
    paths: Option<Vec<String>>,
    table: Option<String>,
    key_hashes: Option<Vec<String>>,
    is_won: Option<bool>,
}

#[tauri::command(rename_all = "snake_case")]
pub async fn conflict_items(
    app: AppHandle,
    app_id: u32,
    mods: Vec<ProfileMod>,
    kind: ConflictKind,
    folder: PathBuf,
    rival: Option<PathBuf>,
    filter: ItemFilter,
) -> Result<Vec<ResolutionItem>, AppError> {
    blocking::run(move || {
        let indexes = app.state::<ModIndexes>();
        indexes.read(&app, app_id, |library| {
            let profile = Profile::new(library, &mods);
            let Some(id) = library.id(&folder) else {
                return Vec::new();
            };
            let Some(own) = profile.position_of(id) else {
                return Vec::new();
            };
            let rival = match &rival {
                Some(rival) => match library.id(rival).and_then(|id| profile.position_of(id)) {
                    Some(position) => Some(position),
                    None => return Vec::new(),
                },
                None => None,
            };
            let scope = PairScope {
                own,
                rival,
                is_won: filter.is_won,
            };
            match kind {
                ConflictKind::Files => file_items(&profile, &scope, filter.paths),
                ConflictKind::Records => {
                    let key_hashes: Option<HashSet<u64>> = filter.key_hashes.map(|hashes| {
                        hashes
                            .iter()
                            .filter_map(|hash| hash.parse::<u64>().ok())
                            .collect()
                    });
                    record_items(&profile, library, id, &scope, filter.table, key_hashes)
                }
            }
        })
    })
    .await
}

fn file_items(
    profile: &Profile,
    scope: &PairScope,
    paths: Option<Vec<String>>,
) -> Vec<ResolutionItem> {
    let wanted: Option<HashSet<String>> = paths.map(|paths| paths.into_iter().collect());
    let conflicts = profile.file_conflicts(|collision| {
        wanted
            .as_ref()
            .is_none_or(|wanted| wanted.contains(collision.path))
            && collision
                .pairs
                .iter()
                .any(|pair| scope.covers(pair.winner, pair.loser))
    });
    conflicts
        .collisions
        .iter()
        .filter(|collision| !conflicts.superseded.contains_key(collision.path))
        .flat_map(|collision| {
            collision
                .pairs
                .iter()
                .filter(|pair| scope.covers(pair.winner, pair.loser))
                .map(|pair| {
                    ResolutionItem::file(
                        profile.mod_id(pair.winner),
                        profile.mod_id(pair.loser),
                        collision.path,
                        pair.fingerprint,
                    )
                })
        })
        .collect()
}

fn record_items(
    profile: &Profile,
    library: &LibraryIndex,
    id: FolderId,
    scope: &PairScope,
    table: Option<String>,
    key_hashes: Option<HashSet<u64>>,
) -> Vec<ResolutionItem> {
    library
        .keys_of(id)
        .filter(|key| table.as_ref().is_none_or(|table| *table == key.table))
        .filter(|key| {
            key_hashes
                .as_ref()
                .is_none_or(|hashes| hashes.contains(&key.key_hash))
        })
        .flat_map(|key| profile.key_losses(key))
        .filter(|loss| scope.covers(loss.winner.position, loss.loser.position))
        .map(|loss| {
            ResolutionItem::record(
                profile.mod_id(loss.winner.position),
                profile.mod_id(loss.loser.position),
                loss.table,
                loss.key_hash,
                loss.fingerprint(),
            )
        })
        .collect()
}
