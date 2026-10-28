use std::collections::{HashMap, HashSet};

use serde::Serialize;
use tauri::{AppHandle, Manager};

use crate::error::AppError;

use super::library::{LibraryIndex, Profile};
use super::{ConflictTotals, ModIndexes, ProfileMod, Ranked, Standing, Standings};

#[derive(Serialize)]
pub struct ProfileConflicts {
    files: Vec<Standing<Rival>>,
    records: Vec<Standing<RecordRival>>,
}

#[derive(Serialize)]
pub struct Rival {
    mod_id: i64,
    files: u32,
    superseded: u32,
}

#[derive(Serialize)]
pub struct RecordRival {
    mod_id: i64,
    rows: u32,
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
) -> Result<ProfileConflicts, AppError> {
    tauri::async_runtime::spawn_blocking(move || {
        let indexes = app.state::<ModIndexes>();
        indexes.read(&app, app_id, |library| {
            let profile = Profile::new(library, &mods);
            ProfileConflicts {
                files: file_standings(&profile, library),
                records: record_standings(&profile, library),
            }
        })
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

impl Ranked for RecordRival {
    type Weight = u32;

    fn weight(&self) -> Self::Weight {
        self.rows
    }
}

fn file_standings(profile: &Profile, _library: &LibraryIndex) -> Vec<Standing<Rival>> {
    let collisions = profile.file_collisions();
    let indices: Vec<usize> = collisions.iter().map(|collision| collision.index).collect();
    let superseded = profile.supersessions(&indices);

    let mut pairs: HashMap<(usize, usize), PairCount> = HashMap::new();
    let mut lost: Vec<HashSet<&str>> = vec![HashSet::new(); profile.len()];
    let mut won: Vec<HashSet<&str>> = vec![HashSet::new(); profile.len()];
    let mut moot: Vec<HashSet<&str>> = vec![HashSet::new(); profile.len()];
    for collision in &collisions {
        let is_superseded = superseded.contains_key(collision.path);
        for (loser, winner) in &collision.pairs {
            let count = pairs.entry((*loser, *winner)).or_default();
            if is_superseded {
                count.superseded += 1;
                moot[*loser].insert(collision.path);
                moot[*winner].insert(collision.path);
            } else {
                count.files += 1;
                lost[*loser].insert(collision.path);
                won[*winner].insert(collision.path);
            }
        }
    }
    let mut standings = Standings::new(profile.mods());
    for ((loser, winner), count) in pairs {
        standings.add(winner, loser, |mod_id| Rival {
            mod_id,
            files: count.files,
            superseded: count.superseded,
        });
    }
    for position in 0..profile.len() {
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

fn record_standings(profile: &Profile, library: &LibraryIndex) -> Vec<Standing<RecordRival>> {
    let mut pairs: HashMap<(usize, usize), u32> = HashMap::new();
    let mut lost: Vec<HashSet<(&str, u64)>> = vec![HashSet::new(); profile.len()];
    let mut won: Vec<HashSet<(&str, u64)>> = vec![HashSet::new(); profile.len()];
    for loss in profile.record_losses(library.shared_keys()) {
        *pairs
            .entry((loss.winner.position, loss.loser.position))
            .or_default() += 1;
        lost[loss.loser.position].insert((loss.table, loss.key_hash));
        won[loss.winner.position].insert((loss.table, loss.key_hash));
    }
    let mut standings = Standings::new(profile.mods());
    for ((winner, loser), rows) in pairs {
        standings.add(winner, loser, |mod_id| RecordRival { mod_id, rows });
    }
    for position in 0..profile.len() {
        standings.set_totals(
            position,
            ConflictTotals {
                loses: lost[position].len() as u32,
                beats: won[position].len() as u32,
                superseded: 0,
            },
        );
    }
    standings.into_standings()
}
