use std::collections::{HashMap, HashSet};
use std::hash::Hash;

use serde::Serialize;
use tauri::{AppHandle, Manager};

use crate::blocking;
use crate::error::AppError;

use super::library::{LibraryIndex, Profile};
use super::resolutions::{Resolution, ResolutionOutcome, Resolutions, Status};
use super::{ConflictTotals, ModIndexes, ProfileMod, Ranked, Standing, Standings};

#[derive(Serialize)]
pub struct ProfileConflicts {
    files: Vec<Standing<Rival>>,
    records: Vec<Standing<RecordRival>>,
    resolutions: ResolutionOutcome,
    schema_stamp: Option<u64>,
}

#[derive(Serialize)]
pub struct Rival {
    mod_id: i64,
    files: u32,
    superseded: u32,
    resolved: u32,
}

#[derive(Serialize)]
pub struct RecordRival {
    mod_id: i64,
    rows: u32,
    resolved: u32,
}

#[derive(Default)]
struct PairCount {
    files: u32,
    superseded: u32,
    resolved: u32,
}

#[derive(Default)]
struct RecordCount {
    rows: u32,
    resolved: u32,
}

struct Touched<T> {
    lost: Vec<HashSet<T>>,
    won: Vec<HashSet<T>>,
    moot: Vec<HashSet<T>>,
    resolved: Vec<HashSet<T>>,
}

#[tauri::command(rename_all = "snake_case")]
pub async fn profile_conflicts(
    app: AppHandle,
    app_id: u32,
    mods: Vec<ProfileMod>,
    resolutions: Vec<Resolution>,
) -> Result<ProfileConflicts, AppError> {
    blocking::run(move || {
        let indexes = app.state::<ModIndexes>();
        indexes.read(&app, app_id, |library| {
            let profile = Profile::new(library, &mods);
            let mut resolutions = Resolutions::new(resolutions);
            let files = file_standings(&profile, &mut resolutions);
            let records = record_standings(&profile, library, &mut resolutions);
            ProfileConflicts {
                files,
                records,
                resolutions: resolutions.into_outcome(&profile.indexed_mod_ids()),
                schema_stamp: profile.schema_stamp(),
            }
        })
    })
    .await
}

impl Ranked for Rival {
    type Weight = (u32, u32, u32);

    fn weight(&self) -> Self::Weight {
        (self.files, self.superseded, self.resolved)
    }
}

impl Ranked for RecordRival {
    type Weight = (u32, u32);

    fn weight(&self) -> Self::Weight {
        (self.rows, self.resolved)
    }
}

impl<T: Hash + Eq> Touched<T> {
    fn new(len: usize) -> Self {
        let sets = || (0..len).map(|_| HashSet::new()).collect();
        Self {
            lost: sets(),
            won: sets(),
            moot: sets(),
            resolved: sets(),
        }
    }

    fn totals(&self, position: usize) -> ConflictTotals {
        let (lost, won) = (&self.lost[position], &self.won[position]);
        ConflictTotals {
            loses: lost.len() as u32,
            beats: won.len() as u32,
            superseded: self.moot[position].len() as u32,
            resolved: self.resolved[position]
                .iter()
                .filter(|item| !lost.contains(item) && !won.contains(item))
                .count() as u32,
        }
    }
}

fn file_standings(profile: &Profile, resolutions: &mut Resolutions) -> Vec<Standing<Rival>> {
    let conflicts = profile.file_conflicts(|_| true);
    let mut pairs: HashMap<(usize, usize), PairCount> = HashMap::new();
    let mut touched: Touched<&str> = Touched::new(profile.len());
    for collision in &conflicts.collisions {
        let is_superseded = conflicts.superseded.contains_key(collision.path);
        for pair in &collision.pairs {
            let (loser, winner) = (pair.loser, pair.winner);
            let (winner_id, loser_id) = (profile.mod_id(winner), profile.mod_id(loser));
            let count = pairs.entry((loser, winner)).or_default();
            if is_superseded {
                resolutions.keep_file(winner_id, loser_id, collision.path);
                count.superseded += 1;
                touched.moot[loser].insert(collision.path);
                touched.moot[winner].insert(collision.path);
            } else if resolutions.file(winner_id, loser_id, collision.path, pair.fingerprint)
                == Status::Resolved
            {
                count.resolved += 1;
                touched.resolved[loser].insert(collision.path);
                touched.resolved[winner].insert(collision.path);
            } else {
                count.files += 1;
                touched.lost[loser].insert(collision.path);
                touched.won[winner].insert(collision.path);
            }
        }
    }
    let mut standings = Standings::new(profile.mods());
    for ((loser, winner), count) in pairs {
        standings.add(winner, loser, |mod_id| Rival {
            mod_id,
            files: count.files,
            superseded: count.superseded,
            resolved: count.resolved,
        });
    }
    for position in 0..profile.len() {
        standings.set_totals(position, touched.totals(position));
    }
    standings.into_standings()
}

fn record_standings(
    profile: &Profile,
    library: &LibraryIndex,
    resolutions: &mut Resolutions,
) -> Vec<Standing<RecordRival>> {
    let mut pairs: HashMap<(usize, usize), RecordCount> = HashMap::new();
    let mut touched: Touched<(&str, u64)> = Touched::new(profile.len());
    for loss in profile.record_losses(library.shared_keys()) {
        let (winner, loser) = (loss.winner.position, loss.loser.position);
        let status = resolutions.record(
            profile.mod_id(winner),
            profile.mod_id(loser),
            loss.table,
            loss.key_hash,
            loss.fingerprint(),
        );
        let count = pairs.entry((winner, loser)).or_default();
        let key = (loss.table, loss.key_hash);
        if status == Status::Resolved {
            count.resolved += 1;
            touched.resolved[loser].insert(key);
            touched.resolved[winner].insert(key);
        } else {
            count.rows += 1;
            touched.lost[loser].insert(key);
            touched.won[winner].insert(key);
        }
    }
    let mut standings = Standings::new(profile.mods());
    for ((winner, loser), count) in pairs {
        standings.add(winner, loser, |mod_id| RecordRival {
            mod_id,
            rows: count.rows,
            resolved: count.resolved,
        });
    }
    for position in 0..profile.len() {
        standings.set_totals(position, touched.totals(position));
    }
    standings.into_standings()
}
