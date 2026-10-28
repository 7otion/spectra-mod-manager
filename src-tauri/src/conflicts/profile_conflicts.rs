use std::collections::{HashMap, HashSet};

use serde::Serialize;
use tauri::{AppHandle, Manager};

use crate::error::AppError;

use super::{
    ConflictTotals, IndexedMods, ModIndexes, ProfileMod, Ranked, RecordIndex, Standing, Standings,
};

#[derive(Serialize)]
pub struct Rival {
    mod_id: i64,
    files: u32,
    superseded: u32,
}

#[derive(Default)]
struct PairCount {
    files: u32,
    superseded: u32,
}

#[tauri::command(rename_all = "snake_case")]
pub async fn profile_conflicts(
    app: AppHandle,
    app_id: u32,
    mods: Vec<ProfileMod>,
) -> Result<Vec<Standing<Rival>>, AppError> {
    tauri::async_runtime::spawn_blocking(move || {
        let indexes = app.state::<ModIndexes>();
        indexes.read(&app, app_id, |index| conflicts_of(&mods, index))
    })
    .await
    .map_err(|error| AppError::Custom(error.to_string()))?
}

impl Ranked for Rival {
    type Weight = (u32, u32);

    fn weight(&self) -> Self::Weight {
        (self.files, self.superseded)
    }
}

fn conflicts_of(mods: &[ProfileMod], index: &IndexedMods) -> Vec<Standing<Rival>> {
    let entries: Vec<_> = mods.iter().map(|item| index.get(&item.folder)).collect();
    let mut owners: HashMap<&str, Vec<usize>> = HashMap::new();
    for (position, entry) in entries.iter().enumerate() {
        let Some(entry) = entry else { continue };
        for path in &entry.index.files {
            owners.entry(path.as_str()).or_default().push(position);
        }
    }
    let mut colliding: Vec<(&str, Vec<(usize, usize)>)> = Vec::new();
    for (path, positions) in owners {
        if positions.len() < 2 {
            continue;
        }
        let mut pairs = Vec::new();
        for (i, loser) in positions.iter().enumerate() {
            for winner in &positions[i + 1..] {
                let (Some(losing), Some(winning)) = (entries[*loser], entries[*winner]) else {
                    continue;
                };
                if mods[*loser].folder != mods[*winner].folder
                    && !losing.is_identical(winning, path)
                {
                    pairs.push((*loser, *winner));
                }
            }
        }
        if !pairs.is_empty() {
            colliding.push((path, pairs));
        }
    }
    let paths: HashSet<&str> = colliding.iter().map(|(path, _)| *path).collect();
    let superseded = if paths.is_empty() {
        HashMap::new()
    } else {
        RecordIndex::new(mods, index).supersessions(&paths)
    };

    let mut pairs: HashMap<(usize, usize), PairCount> = HashMap::new();
    let mut lost: Vec<HashSet<&str>> = vec![HashSet::new(); mods.len()];
    let mut won: Vec<HashSet<&str>> = vec![HashSet::new(); mods.len()];
    let mut moot: Vec<HashSet<&str>> = vec![HashSet::new(); mods.len()];
    for (path, owners) in colliding {
        let is_superseded = superseded.contains_key(path);
        for (loser, winner) in owners {
            let count = pairs.entry((loser, winner)).or_default();
            if is_superseded {
                count.superseded += 1;
                moot[loser].insert(path);
                moot[winner].insert(path);
            } else {
                count.files += 1;
                lost[loser].insert(path);
                won[winner].insert(path);
            }
        }
    }
    let mut standings = Standings::new(mods);
    for ((loser, winner), count) in pairs {
        standings.add(winner, loser, |mod_id| Rival {
            mod_id,
            files: count.files,
            superseded: count.superseded,
        });
    }
    for position in 0..mods.len() {
        standings.set_totals(
            position,
            ConflictTotals {
                loses: lost[position].len() as u32,
                beats: won[position].len() as u32,
                superseded: moot[position].len() as u32,
            },
        );
    }
    standings.into_standings()
}
