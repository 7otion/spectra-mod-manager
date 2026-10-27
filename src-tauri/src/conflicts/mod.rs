use std::collections::HashMap;
use std::fs;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::UNIX_EPOCH;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use crate::error::AppError;

pub mod conflict_files;
pub mod index_mods;
pub mod profile_conflicts;

const CACHE_FORMAT: u32 = 2;

#[derive(Serialize, Deserialize, Clone, Default)]
pub struct IndexedMod {
    pub signature: u64,
    pub files: Vec<String>,
    pub hashes: HashMap<String, u64>,
    pub dependencies: Vec<String>,
}

#[derive(Serialize, Deserialize, Default)]
struct CacheFile {
    format: u32,
    mods: HashMap<PathBuf, IndexedMod>,
}

#[derive(Default)]
pub struct GameIndex {
    pub mods: HashMap<PathBuf, IndexedMod>,
    is_loaded: bool,
}

#[derive(Default)]
pub struct PackIndexes {
    games: Mutex<HashMap<u32, GameIndex>>,
}

impl PackIndexes {
    pub fn read<T>(
        &self,
        app: &AppHandle,
        app_id: u32,
        read: impl FnOnce(&GameIndex) -> T,
    ) -> Result<T, AppError> {
        let mut games = self.games.lock().map_err(|_| poisoned())?;
        let index = games.entry(app_id).or_default();
        if !index.is_loaded {
            index.mods = load(app, app_id);
            index.is_loaded = true;
        }
        Ok(read(index))
    }

    pub fn replace(
        &self,
        app: &AppHandle,
        app_id: u32,
        mods: HashMap<PathBuf, IndexedMod>,
    ) -> Result<(), AppError> {
        save(app, app_id, &mods)?;
        let mut games = self.games.lock().map_err(|_| poisoned())?;
        games.insert(
            app_id,
            GameIndex {
                mods,
                is_loaded: true,
            },
        );
        Ok(())
    }
}

pub fn folder_signature(folder: &Path) -> Result<u64, AppError> {
    let mut entries: Vec<(String, u64, u64)> = Vec::new();
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        let metadata = entry.metadata()?;
        if !metadata.is_file() {
            continue;
        }
        let modified = metadata
            .modified()
            .ok()
            .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
            .map(|duration| duration.as_secs())
            .unwrap_or_default();
        entries.push((
            entry.file_name().to_string_lossy().into_owned(),
            metadata.len(),
            modified,
        ));
    }
    entries.sort();
    let mut hasher = DefaultHasher::new();
    entries.hash(&mut hasher);
    Ok(hasher.finish())
}

pub fn hash_bytes(data: &[u8]) -> u64 {
    let mut hasher = DefaultHasher::new();
    data.hash(&mut hasher);
    hasher.finish()
}

pub fn shared_files<'a>(a: &'a IndexedMod, b: &'a IndexedMod) -> Vec<&'a str> {
    let mut shared = Vec::new();
    let (mut i, mut j) = (0, 0);
    while i < a.files.len() && j < b.files.len() {
        match a.files[i].as_str().cmp(b.files[j].as_str()) {
            std::cmp::Ordering::Less => i += 1,
            std::cmp::Ordering::Greater => j += 1,
            std::cmp::Ordering::Equal => {
                let path = a.files[i].as_str();
                if !is_identical(a, b, path) {
                    shared.push(path);
                }
                i += 1;
                j += 1;
            }
        }
    }
    shared
}

pub fn is_identical(a: &IndexedMod, b: &IndexedMod, path: &str) -> bool {
    match (a.hashes.get(path), b.hashes.get(path)) {
        (Some(left), Some(right)) => left == right,
        _ => false,
    }
}

fn cache_path(app: &AppHandle, app_id: u32) -> Result<PathBuf, AppError> {
    Ok(app
        .path()
        .app_cache_dir()?
        .join(format!("pack-index-{app_id}.json")))
}

fn load(app: &AppHandle, app_id: u32) -> HashMap<PathBuf, IndexedMod> {
    let Ok(path) = cache_path(app, app_id) else {
        return HashMap::new();
    };
    let Ok(bytes) = fs::read(&path) else {
        return HashMap::new();
    };
    match serde_json::from_slice::<CacheFile>(&bytes) {
        Ok(cache) if cache.format == CACHE_FORMAT => cache.mods,
        _ => HashMap::new(),
    }
}

fn save(app: &AppHandle, app_id: u32, mods: &HashMap<PathBuf, IndexedMod>) -> Result<(), AppError> {
    let path = cache_path(app, app_id)?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let cache = CacheFile {
        format: CACHE_FORMAT,
        mods: mods.clone(),
    };
    fs::write(path, serde_json::to_vec(&cache)?)?;
    Ok(())
}

fn poisoned() -> AppError {
    AppError::Custom("pack index lock poisoned".to_owned())
}
