use std::collections::HashMap;
use std::path::PathBuf;

use serde::Serialize;
use tauri::{AppHandle, Manager};

use crate::error::AppError;

use super::library::Profile;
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
}

#[tauri::command(rename_all = "snake_case")]
pub async fn rival_tables(
    app: AppHandle,
    app_id: u32,
    mods: Vec<ProfileMod>,
    folder: PathBuf,
    rival: PathBuf,
) -> Result<RivalTables, AppError> {
    tauri::async_runtime::spawn_blocking(move || {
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
            let mut won: HashMap<(&str, &str, &str), u32> = HashMap::new();
            let mut lost: HashMap<(&str, &str, &str), u32> = HashMap::new();
            for loss in profile.record_losses(library.keys_of(id)) {
                let positions = (loss.winner.position, loss.loser.position);
                let counts = if positions == (own, other) {
                    &mut won
                } else if positions == (other, own) {
                    &mut lost
                } else {
                    continue;
                };
                *counts
                    .entry((
                        loss.table,
                        loss.winner.fragment.name(),
                        loss.loser.fragment.name(),
                    ))
                    .or_default() += 1;
            }
            RivalTables {
                won: table_pairs(won),
                lost: table_pairs(lost),
            }
        })
    })
    .await
    .map_err(|error| AppError::Custom(error.to_string()))?
}

fn table_pairs(counts: HashMap<(&str, &str, &str), u32>) -> Vec<TablePair> {
    let mut tables: Vec<TablePair> = counts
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
    tables
}
