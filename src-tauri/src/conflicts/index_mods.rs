use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

use rayon::prelude::*;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::error::AppError;
use crate::games::{self, GameSupport};

use super::{IndexedMod, PackIndexes, folder_signature};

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
    requires: Vec<String>,
}

#[derive(Serialize)]
pub struct IndexReport {
    failed: Vec<PathBuf>,
    dependencies: Vec<FolderDependencies>,
}

struct Indexing {
    app: AppHandle,
    app_id: u32,
    game: &'static dyn GameSupport,
}

#[tauri::command(rename_all = "snake_case")]
pub async fn index_mods(
    app: AppHandle,
    app_id: u32,
    folders: Vec<PathBuf>,
) -> Result<IndexReport, AppError> {
    let game = games::find(app_id)?;
    let indexing = Indexing { app, app_id, game };
    tauri::async_runtime::spawn_blocking(move || indexing.run(folders))
        .await
        .map_err(|error| AppError::Custom(error.to_string()))?
}

impl Indexing {
    fn run(&self, folders: Vec<PathBuf>) -> Result<IndexReport, AppError> {
        let started = Instant::now();
        let indexes = self.app.state::<PackIndexes>();
        let known: HashMap<PathBuf, IndexedMod> =
            indexes.read(&self.app, self.app_id, |index| index.mods.clone())?;
        let signatures: Vec<(PathBuf, u64)> = folders
            .iter()
            .filter_map(|folder| Some((folder.clone(), folder_signature(folder).ok()?)))
            .collect();
        let stale: Vec<&(PathBuf, u64)> = signatures
            .iter()
            .filter(|(folder, signature)| {
                known
                    .get(folder)
                    .is_none_or(|entry| entry.signature != *signature)
            })
            .collect();

        let done = AtomicUsize::new(0);
        self.report(IndexStep::Index, 0, stale.len());
        let indexed: Vec<(PathBuf, Result<IndexedMod, AppError>)> = stale
            .par_iter()
            .map(|(folder, signature)| {
                let result = self.game.index_mod(folder).map(|index| IndexedMod {
                    signature: *signature,
                    files: index.files,
                    hashes: HashMap::new(),
                    dependencies: index.dependencies,
                });
                self.report(
                    IndexStep::Index,
                    done.fetch_add(1, Ordering::SeqCst) + 1,
                    stale.len(),
                );
                (folder.clone(), result)
            })
            .collect();

        let mut mods: HashMap<PathBuf, IndexedMod> = signatures
            .iter()
            .filter_map(|(folder, _)| Some((folder.clone(), known.get(folder)?.clone())))
            .collect();
        let mut failed = Vec::new();
        let mut indexed_count = 0;
        for (folder, result) in indexed {
            match result {
                Ok(entry) => {
                    mods.insert(folder, entry);
                    indexed_count += 1;
                }
                Err(error) => {
                    tracing::warn!(folder = %folder.display(), %error, "mod not indexed");
                    mods.remove(&folder);
                    failed.push(folder);
                }
            }
        }

        let hashed = self.hash_shared(&mut mods)?;
        let dependencies = mods
            .iter()
            .map(|(folder, entry)| FolderDependencies {
                folder: folder.clone(),
                requires: entry.dependencies.clone(),
            })
            .collect();
        indexes.replace(&self.app, self.app_id, mods)?;
        tracing::info!(
            app_id = self.app_id,
            indexed = indexed_count,
            hashed,
            failed = failed.len(),
            elapsed_ms = started.elapsed().as_millis() as u64,
            "packs indexed"
        );
        Ok(IndexReport {
            failed,
            dependencies,
        })
    }

    fn hash_shared(&self, mods: &mut HashMap<PathBuf, IndexedMod>) -> Result<usize, AppError> {
        let mut owners: HashMap<&str, Vec<&PathBuf>> = HashMap::new();
        for (folder, entry) in mods.iter() {
            for path in &entry.files {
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
            return Ok(0);
        }
        let done = AtomicUsize::new(0);
        let total = wanted.len();
        self.report(IndexStep::Hash, 0, total);
        let hashed: Vec<(PathBuf, HashMap<String, u64>)> = wanted
            .into_par_iter()
            .map(|(folder, paths)| {
                let hashes = self
                    .game
                    .hash_mod_files(&folder, &paths)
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
            if let Some(entry) = mods.get_mut(&folder) {
                let known: HashSet<String> = entry.files.iter().cloned().collect();
                for (path, hash) in hashes {
                    if known.contains(&path) {
                        entry.hashes.insert(path, hash);
                        count += 1;
                    }
                }
            }
        }
        Ok(count)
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
