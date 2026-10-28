use std::collections::{HashMap, HashSet};

use serde::Serialize;
use tauri::{AppHandle, Manager};

use crate::error::AppError;

use super::{
    ConflictTotals, IndexedMods, ModIndexes, ProfileMod, Ranked, RecordIndex, Standing, Standings,
};

#[derive(Serialize, Clone)]
pub struct TablePair {
    table: String,
    winner_fragment: String,
    loser_fragment: String,
    rows: u32,
}

#[derive(Serialize)]
pub struct RecordRival {
    mod_id: i64,
    rows: u32,
    tables: Vec<TablePair>,
}

#[tauri::command(rename_all = "snake_case")]
pub async fn profile_record_conflicts(
    app: AppHandle,
    app_id: u32,
    mods: Vec<ProfileMod>,
) -> Result<Vec<Standing<RecordRival>>, AppError> {
    tauri::async_runtime::spawn_blocking(move || {
        let indexes = app.state::<ModIndexes>();
        indexes.read(&app, app_id, |index| conflicts_of(&mods, index))
    })
    .await
    .map_err(|error| AppError::Custom(error.to_string()))?
}

impl Ranked for RecordRival {
    type Weight = u32;

    fn weight(&self) -> Self::Weight {
        self.rows
    }
}

fn conflicts_of(mods: &[ProfileMod], index: &IndexedMods) -> Vec<Standing<RecordRival>> {
    let records = RecordIndex::new(mods, index);
    let mut pairs: HashMap<(usize, usize), HashMap<(&str, &str, &str), u32>> = HashMap::new();
    let mut lost: Vec<HashSet<(&str, u64)>> = vec![HashSet::new(); mods.len()];
    let mut won: Vec<HashSet<(&str, u64)>> = vec![HashSet::new(); mods.len()];
    for (table, key_hash, carriers) in records.contested() {
        let winner = &carriers[0];
        let mut counted: HashSet<usize> = HashSet::new();
        for loser in &carriers[1..] {
            if loser.position == winner.position
                || loser.row_hash == winner.row_hash
                || mods[loser.position].folder == mods[winner.position].folder
                || !counted.insert(loser.position)
            {
                continue;
            }
            *pairs
                .entry((winner.position, loser.position))
                .or_default()
                .entry((table, winner.fragment.name(), loser.fragment.name()))
                .or_default() += 1;
            lost[loser.position].insert((table, key_hash));
            won[winner.position].insert((table, key_hash));
        }
    }

    let mut standings = Standings::new(mods);
    for position in 0..mods.len() {
        standings.set_totals(
            position,
            ConflictTotals {
                loses: lost[position].len() as u32,
                beats: won[position].len() as u32,
                superseded: 0,
            },
        );
    }
    for ((winner, loser), tables) in pairs {
        let rows = tables.values().sum();
        let mut tables: Vec<TablePair> = tables
            .into_iter()
            .map(
                |((table, winner_fragment, loser_fragment), rows)| TablePair {
                    table: table.to_owned(),
                    winner_fragment: winner_fragment.to_owned(),
                    loser_fragment: loser_fragment.to_owned(),
                    rows,
                },
            )
            .collect();
        tables.sort_by(|a, b| b.rows.cmp(&a.rows).then(a.table.cmp(&b.table)));
        standings.add(winner, loser, |mod_id| RecordRival {
            mod_id,
            rows,
            tables: tables.clone(),
        });
    }
    standings.into_standings()
}
