use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

use rayon::prelude::*;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::blocking;
use crate::error::AppError;
use crate::games::{self, GameSupport, ModIndex, RequiredMod};
use crate::library::mods_folder::ModsFolder;
use crate::schemas::SchemaFiles;

use super::library::LibraryIndex;
use super::{IndexedMod, IndexedMods, ModIndexes, folder_signature};

const PROGRESS_EVENT: &str = "index-progress";
const PROGRESS_EVERY: usize = 25;

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
enum IndexStep {
    Index,
    Hash,
}

#[derive(Clone, Serialize)]
struct IndexProgress {
    app_id: u32,
    step: IndexStep,
    done: usize,
    total: usize,
}

#[derive(Serialize)]
pub struct FolderDependencies {
    folder: PathBuf,
    requires: Vec<RequiredMod>,
}

#[derive(Serialize)]
pub struct IndexReport {
    failed: Vec<PathBuf>,
    dependencies: Vec<FolderDependencies>,
    is_changed: bool,
}

struct Indexing {
    app: AppHandle,
    app_id: u32,
    game: &'static dyn GameSupport,
    mods_folder: ModsFolder,
}

#[tauri::command(rename_all = "snake_case")]
pub async fn index_mods(
    app: AppHandle,
    app_id: u32,
    folders: Vec<PathBuf>,
) -> Result<IndexReport, AppError> {
    let game = games::find(app_id)?;
    let mods_folder = ModsFolder::of(&app, game).await?;
    let indexing = Indexing {
        app,
        app_id,
        game,
        mods_folder,
    };
    blocking::run(move || indexing.run(folders)).await
}

impl Indexing {
    fn run(&self, folders: Vec<PathBuf>) -> Result<IndexReport, AppError> {
        let started = Instant::now();
        let indexes = self.app.state::<ModIndexes>();
        let known: IndexedMods = indexes.read(&self.app, self.app_id, LibraryIndex::mods)?;
        let schema = SchemaFiles::for_game(&self.app, self.app_id)?.and_then(|files| {
            files
                .installed()
                .map(|installed| (files.path(), installed.downloaded_at))
        });
        let schema_stamp = schema.as_ref().map(|(_, stamp)| *stamp);
        let schema_path = schema.as_ref().map(|(path, _)| path.as_path());
        let signatures: Vec<(PathBuf, u64)> = folders
            .par_iter()
            .filter_map(|folder| {
                let signature = folder_signature(&self.mods_folder.resolve(folder)).ok()?;
                Some((folder.clone(), signature))
            })
            .collect();
        let stale: Vec<&(PathBuf, u64)> = signatures
            .iter()
            .filter(|(folder, signature)| {
                known.get(folder).is_none_or(|entry| {
                    entry.signature != *signature || entry.schema_stamp != schema_stamp
                })
            })
            .collect();

        let done = AtomicUsize::new(0);
        self.report(IndexStep::Index, 0, stale.len());
        let indexed: Vec<(PathBuf, Result<IndexedMod, AppError>)> = stale
            .par_iter()
            .map(|(folder, signature)| {
                let result = self
                    .game
                    .index_mod(&self.mods_folder.resolve(folder), schema_path)
                    .map(|contents| IndexedMod {
                        signature: *signature,
                        hashes: HashMap::new(),
                        schema_stamp,
                        index: ModIndex::from(contents),
                    });
                self.report(
                    IndexStep::Index,
                    done.fetch_add(1, Ordering::SeqCst) + 1,
                    stale.len(),
                );
                (folder.clone(), result)
            })
            .collect();

        let mut mods: IndexedMods = signatures
            .iter()
            .filter_map(|(folder, _)| Some((folder.clone(), known.get(folder)?.clone())))
            .collect();
        let removed = known.len() - mods.len();
        drop(known);
        let mut failed = Vec::new();
        let mut indexed_count = 0;
        for (folder, result) in indexed {
            match result {
                Ok(entry) => {
                    mods.insert(folder, Arc::new(entry));
                    indexed_count += 1;
                }
                Err(error) => {
                    tracing::warn!(folder = %folder.display(), %error, "mod not indexed");
                    failed.push(folder);
                }
            }
        }

        let hashed = self.hash_shared(&mut mods);
        let dependencies = mods
            .iter()
            .map(|(folder, entry)| FolderDependencies {
                folder: folder.clone(),
                requires: entry.index.dependencies.clone(),
            })
            .collect();
        let is_changed = indexed_count > 0 || removed > 0 || hashed > 0;
        indexes.replace(&self.app, self.app_id, mods, is_changed)?;
        tracing::info!(
            app_id = self.app_id,
            indexed = indexed_count,
            hashed,
            removed,
            failed = failed.len(),
            is_changed,
            elapsed_ms = started.elapsed().as_millis() as u64,
            "mods indexed"
        );
        Ok(IndexReport {
            failed,
            dependencies,
            is_changed,
        })
    }

    fn hash_shared(&self, mods: &mut IndexedMods) -> usize {
        let mut owners: HashMap<&str, Vec<&PathBuf>> = HashMap::new();
        for (folder, entry) in mods.iter() {
            for path in &entry.index.files {
                owners.entry(path.as_str()).or_default().push(folder);
            }
        }
        let mut wanted: HashMap<PathBuf, Vec<String>> = HashMap::new();
        for (path, folders) in owners {
            if folders.len() < 2 {
                continue;
            }
            for folder in folders {
                if !mods[folder].hashes.contains_key(path) {
                    wanted
                        .entry(folder.clone())
                        .or_default()
                        .push(path.to_owned());
                }
            }
        }
        if wanted.is_empty() {
            return 0;
        }
        let done = AtomicUsize::new(0);
        let total = wanted.len();
        self.report(IndexStep::Hash, 0, total);
        let hashed: Vec<(PathBuf, HashMap<String, u64>)> = wanted
            .into_par_iter()
            .map(|(folder, paths)| {
                let hashes = self
                    .game
                    .hash_mod_files(&self.mods_folder.resolve(&folder), &paths)
                    .unwrap_or_default();
                self.report(
                    IndexStep::Hash,
                    done.fetch_add(1, Ordering::SeqCst) + 1,
                    total,
                );
                (folder, hashes)
            })
            .collect();
        let mut count = 0;
        for (folder, hashes) in hashed {
            if hashes.is_empty() {
                continue;
            }
            let Some(entry) = mods.get_mut(&folder) else {
                continue;
            };
            let entry = Arc::make_mut(entry);
            for (path, hash) in hashes {
                if entry.index.files.binary_search(&path).is_ok() {
                    entry.hashes.insert(path, hash);
                    count += 1;
                }
            }
        }
        count
    }

    fn report(&self, step: IndexStep, done: usize, total: usize) {
        if done % PROGRESS_EVERY != 0 && done != total {
            return;
        }
        let progress = IndexProgress {
            app_id: self.app_id,
            step,
            done,
            total,
        };
        if let Err(error) = self.app.emit(PROGRESS_EVENT, &progress) {
            tracing::warn!(%error, "index progress not sent");
        }
    }
}
