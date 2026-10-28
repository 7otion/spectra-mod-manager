use std::borrow::Cow;
use std::path::PathBuf;

use rayon::prelude::*;
use serde::Serialize;
use tauri::{AppHandle, Manager};

use crate::blocking;
use crate::error::AppError;
use crate::games::{self, DecodedFragment};
use crate::library::mods_folder::ModsFolder;
use crate::schemas::SchemaFiles;

use super::library::Profile;
use super::{ModIndexes, ProfileMod};

#[derive(Serialize)]
pub struct RecordRow {
    mod_id: i64,
    fragment: String,
    cells: Vec<String>,
    agrees: Vec<bool>,
    is_winner: bool,
    is_same_as_winner: bool,
}

#[derive(Serialize)]
pub struct MissingRow {
    mod_id: i64,
    fragment: String,
}

#[derive(Serialize)]
pub struct RecordRows {
    columns: Vec<String>,
    key_columns: Vec<usize>,
    uniform: Vec<bool>,
    rows: Vec<RecordRow>,
    missing: Vec<MissingRow>,
}

struct RowSource {
    mod_id: i64,
    folder: PathBuf,
    path: String,
    fragment: String,
    row: usize,
    row_hash: u64,
    is_winner: bool,
}

#[derive(Default)]
struct UnionColumns {
    names: Vec<String>,
    defaults: Vec<Option<String>>,
    numeric: Vec<bool>,
    key_names: Vec<String>,
}

#[tauri::command(rename_all = "snake_case")]
pub async fn record_rows(
    app: AppHandle,
    app_id: u32,
    mods: Vec<ProfileMod>,
    table: String,
    key_hash: String,
) -> Result<RecordRows, AppError> {
    let key_hash: u64 = key_hash
        .parse()
        .map_err(|_| AppError::Custom(format!("{key_hash} is not a record key hash")))?;
    let game = games::find(app_id)?;
    let mods_folder = ModsFolder::of(&app, game).await?;
    blocking::run(move || {
        let indexes = app.state::<ModIndexes>();
        let sources: Vec<RowSource> = indexes.read(&app, app_id, |library| {
            let profile = Profile::new(library, &mods);
            let Some(key) = library.shared_key(&table, key_hash) else {
                return Vec::new();
            };
            profile
                .carriers(key)
                .iter()
                .enumerate()
                .map(|(at, carrier)| RowSource {
                    mod_id: profile.mod_id(carrier.position),
                    folder: mods_folder.resolve(profile.folder_of(carrier.position)),
                    path: carrier.fragment.path.clone(),
                    fragment: carrier.fragment.name().to_owned(),
                    row: carrier.row as usize,
                    row_hash: carrier.row_hash,
                    is_winner: at == 0,
                })
                .collect()
        })?;
        let schema = SchemaFiles::installed_path(&app, app_id)?;
        let decoded: Vec<Option<(DecodedFragment, usize)>> = sources
            .par_iter()
            .map(|source| {
                let fragment = game
                    .decode_fragment(&source.folder, &source.path, schema.as_deref())
                    .ok()
                    .flatten()?;
                let row = fragment.find_row(source.row, key_hash)?;
                Some((fragment, row))
            })
            .collect();
        Ok(RecordRows::new(&sources, decoded))
    })
    .await
}

impl RecordRows {
    fn new(sources: &[RowSource], decoded: Vec<Option<(DecodedFragment, usize)>>) -> Self {
        let mut columns = UnionColumns::default();
        for (fragment, _) in decoded.iter().flatten() {
            columns.add(fragment);
        }
        let mut found: Vec<(&RowSource, Vec<String>)> = Vec::new();
        let mut missing = Vec::new();
        for (source, decoded) in sources.iter().zip(decoded).rev() {
            match decoded {
                Some((fragment, row)) => found.push((source, columns.cells_of(&fragment, row))),
                None => missing.push(MissingRow {
                    mod_id: source.mod_id,
                    fragment: source.fragment.clone(),
                }),
            }
        }
        let canonical: Vec<Vec<Cow<str>>> = found
            .iter()
            .map(|(_, cells)| columns.canonical_cells(cells))
            .collect();
        let winner = found.iter().position(|(source, _)| source.is_winner);
        let agrees: Vec<Vec<bool>> = canonical
            .iter()
            .map(|cells| {
                cells
                    .iter()
                    .enumerate()
                    .map(|(column, cell)| winner.is_some_and(|at| canonical[at][column] == *cell))
                    .collect()
            })
            .collect();
        let uniform = (0..columns.names.len())
            .map(|column| {
                canonical
                    .iter()
                    .all(|cells| cells[column] == canonical[0][column])
            })
            .collect();
        drop(canonical);
        let winner_row_hash = sources
            .iter()
            .find(|source| source.is_winner)
            .map(|source| source.row_hash);
        let rows = found
            .into_iter()
            .zip(agrees)
            .map(|((source, cells), agrees)| RecordRow {
                mod_id: source.mod_id,
                fragment: source.fragment.clone(),
                cells,
                agrees,
                is_winner: source.is_winner,
                is_same_as_winner: winner_row_hash == Some(source.row_hash),
            })
            .collect();
        Self {
            key_columns: columns.key_columns(),
            columns: columns.names,
            uniform,
            rows,
            missing,
        }
    }
}

impl UnionColumns {
    fn add(&mut self, fragment: &DecodedFragment) {
        for (index, column) in fragment.columns.iter().enumerate() {
            if self.names.contains(column) {
                continue;
            }
            self.names.push(column.clone());
            self.defaults
                .push(fragment.defaults.get(index).cloned().flatten());
            self.numeric
                .push(fragment.numeric.get(index).copied().unwrap_or(false));
        }
        if self.key_names.is_empty() {
            self.key_names = fragment
                .key_columns
                .iter()
                .filter_map(|index| fragment.columns.get(*index).cloned())
                .collect();
        }
    }

    fn cells_of(&self, fragment: &DecodedFragment, row: usize) -> Vec<String> {
        let cells = &fragment.rows[row];
        self.names
            .iter()
            .enumerate()
            .map(|(at, name)| {
                fragment
                    .columns
                    .iter()
                    .position(|column| column == name)
                    .and_then(|own_at| cells.get(own_at).cloned())
                    .or_else(|| self.defaults[at].clone())
                    .unwrap_or_default()
            })
            .collect()
    }

    fn canonical_cells<'a>(&self, cells: &'a [String]) -> Vec<Cow<'a, str>> {
        cells
            .iter()
            .enumerate()
            .map(|(column, cell)| DecodedFragment::canonical_cell(cell, self.numeric[column]))
            .collect()
    }

    fn key_columns(&self) -> Vec<usize> {
        self.key_names
            .iter()
            .filter_map(|name| self.names.iter().position(|column| column == name))
            .collect()
    }
}
