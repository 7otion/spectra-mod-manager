use std::collections::HashMap;
use std::path::PathBuf;

use serde::Serialize;
use tauri::{AppHandle, Manager};

use crate::blocking;
use crate::error::AppError;

use super::library::{PairScope, Profile};
use super::resolutions::{Resolution, Resolutions, Status};
use super::{ModIndexes, ProfileMod};

#[derive(Serialize, Default)]
pub struct RivalTables {
    won: Vec<TablePair>,
    lost: Vec<TablePair>,
}

#[derive(Serialize)]
pub struct TablePair {
    table: String,
    winner_fragment: String,
    loser_fragment: String,
    rows: u32,
    changed: u32,
    resolved: u32,
}

#[derive(Default)]
struct RowCount {
    rows: u32,
    changed: u32,
    resolved: u32,
}

#[tauri::command(rename_all = "snake_case")]
pub async fn rival_tables(
    app: AppHandle,
    app_id: u32,
    mods: Vec<ProfileMod>,
    folder: PathBuf,
    rival: PathBuf,
    resolutions: Vec<Resolution>,
) -> Result<RivalTables, AppError> {
    blocking::run(move || {
        let indexes = app.state::<ModIndexes>();
        indexes.read(&app, app_id, |library| {
            let profile = Profile::new(library, &mods);
            let (Some(id), Some(rival_id)) = (library.id(&folder), library.id(&rival)) else {
                return RivalTables::default();
            };
            let (Some(own), Some(other)) = (profile.position_of(id), profile.position_of(rival_id))
            else {
                return RivalTables::default();
            };
            let scope = PairScope {
                own,
                rival: Some(other),
                is_won: None,
            };
            let mut resolutions = Resolutions::new(resolutions);
            let mut won: HashMap<(&str, &str, &str), RowCount> = HashMap::new();
            let mut lost: HashMap<(&str, &str, &str), RowCount> = HashMap::new();
            for loss in profile.record_losses(library.keys_of(id)) {
                let (winner, loser) = (loss.winner.position, loss.loser.position);
                if !scope.covers(winner, loser) {
                    continue;
                }
                let counts = if winner == own { &mut won } else { &mut lost };
                let status = resolutions.record(
                    profile.mod_id(winner),
                    profile.mod_id(loser),
                    loss.table,
                    loss.key_hash,
                    loss.fingerprint(),
                );
                let count = counts
                    .entry((
                        loss.table,
                        loss.winner.fragment.name(),
                        loss.loser.fragment.name(),
                    ))
                    .or_default();
                match status {
                    Status::Resolved => count.resolved += 1,
                    Status::Changed => {
                        count.rows += 1;
                        count.changed += 1;
                    }
                    Status::Live => count.rows += 1,
                }
            }
            RivalTables {
                won: table_pairs(won),
                lost: table_pairs(lost),
            }
        })
    })
    .await
}

fn table_pairs(counts: HashMap<(&str, &str, &str), RowCount>) -> Vec<TablePair> {
    let mut tables: Vec<TablePair> = counts
        .into_iter()
        .map(
            |((table, winner_fragment, loser_fragment), count)| TablePair {
                table: table.to_owned(),
                winner_fragment: winner_fragment.to_owned(),
                loser_fragment: loser_fragment.to_owned(),
                rows: count.rows,
                changed: count.changed,
                resolved: count.resolved,
            },
        )
        .collect();
    tables.sort_by(|a, b| {
        (b.rows, b.resolved)
            .cmp(&(a.rows, a.resolved))
            .then(a.table.cmp(&b.table))
    });
    tables
}
