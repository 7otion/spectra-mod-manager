use std::cmp::{Ordering, Reverse};
use std::collections::HashMap;
use std::fs;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::UNIX_EPOCH;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};
use xxhash_rust::xxh3::{Xxh3, xxh3_64};

use crate::error::AppError;
use crate::games::{self, DecodedFragment, ModIndex};

pub mod conflict_files;
pub mod conflict_items;
pub mod index_mods;
pub mod library;
pub mod profile_conflicts;
pub mod record_rows;
pub mod record_tree;
pub mod resolutions;
pub mod rival_tables;

use library::LibraryIndex;

const CACHE_FORMAT: u32 = 11;
const TEXT_END: u8 = 0xff;
const CACHE_NAME: &str = "mod-index";
const CACHE_EXTENSION: &str = "bin";
const CACHE_STAGING_EXTENSION: &str = "bin.tmp";

pub type IndexedMods = HashMap<PathBuf, Arc<IndexedMod>>;

#[derive(Serialize, Deserialize, Clone)]
pub struct IndexedMod {
    pub signature: u64,
    pub hashes: HashMap<String, u64>,
    pub schema_stamp: Option<u64>,
    pub index: ModIndex,
}

#[derive(Deserialize)]
pub struct ProfileMod {
    pub mod_id: i64,
    pub folder: PathBuf,
}

pub trait Ranked {
    type Weight: Ord;

    fn weight(&self) -> Self::Weight;
}

#[derive(Serialize, Clone, Copy, Default)]
pub struct ConflictTotals {
    pub loses: u32,
    pub beats: u32,
    pub superseded: u32,
    pub resolved: u32,
}

#[derive(Serialize)]
pub struct Standing<R> {
    mod_id: i64,
    totals: ConflictTotals,
    loses: Vec<R>,
    beats: Vec<R>,
}

pub struct Standings<'m, R> {
    mods: &'m [ProfileMod],
    totals: Vec<ConflictTotals>,
    loses: Vec<Vec<R>>,
    beats: Vec<Vec<R>>,
}

#[derive(Default)]
pub struct KeyTexts {
    texts: HashMap<String, HashMap<u64, String>>,
}

#[derive(Default)]
pub struct ModIndexes {
    games: Mutex<HashMap<u32, Arc<LibraryIndex>>>,
}

#[derive(Default)]
pub struct StableHasher {
    state: Xxh3,
}

#[derive(Deserialize)]
struct CacheFile {
    format: u32,
    mods: HashMap<PathBuf, IndexedMod>,
}

#[derive(Serialize)]
struct CacheFileRef<'a> {
    format: u32,
    mods: HashMap<&'a Path, &'a IndexedMod>,
}

impl ModIndexes {
    pub fn read<T>(
        &self,
        app: &AppHandle,
        app_id: u32,
        read: impl FnOnce(&LibraryIndex) -> T,
    ) -> Result<T, AppError> {
        let library = self.snapshot(app, app_id)?;
        Ok(read(&library))
    }

    pub fn replace(
        &self,
        app: &AppHandle,
        app_id: u32,
        mods: IndexedMods,
        is_changed: bool,
    ) -> Result<(), AppError> {
        if is_changed {
            CacheFileRef::new(&mods).save(app, app_id)?;
        }
        let rules = games::find(app_id)?.conflict_rules();
        let library = Arc::new(LibraryIndex::build(mods, rules));
        let mut games = self.games.lock().map_err(|_| poisoned())?;
        games.insert(app_id, library);
        Ok(())
    }

    fn snapshot(&self, app: &AppHandle, app_id: u32) -> Result<Arc<LibraryIndex>, AppError> {
        let rules = games::find(app_id)?.conflict_rules();
        let mut games = self.games.lock().map_err(|_| poisoned())?;
        let library = games
            .entry(app_id)
            .or_insert_with(|| Arc::new(LibraryIndex::build(CacheFile::load(app, app_id), rules)));
        Ok(library.clone())
    }
}

impl IndexedMod {
    pub fn shared_files<'a>(&'a self, rival: &'a IndexedMod) -> Vec<&'a str> {
        let (files, rival_files) = (&self.index.files, &rival.index.files);
        let mut shared = Vec::new();
        let (mut i, mut j) = (0, 0);
        while i < files.len() && j < rival_files.len() {
            match files[i].as_str().cmp(rival_files[j].as_str()) {
                Ordering::Less => i += 1,
                Ordering::Greater => j += 1,
                Ordering::Equal => {
                    let path = files[i].as_str();
                    if !self.is_identical(rival, path) {
                        shared.push(path);
                    }
                    i += 1;
                    j += 1;
                }
            }
        }
        shared
    }

    pub fn is_identical(&self, rival: &IndexedMod, path: &str) -> bool {
        match (self.hashes.get(path), rival.hashes.get(path)) {
            (Some(left), Some(right)) => left == right,
            _ => false,
        }
    }
}

impl<'m, R: Ranked> Standings<'m, R> {
    pub fn new(mods: &'m [ProfileMod]) -> Self {
        Self {
            mods,
            totals: vec![ConflictTotals::default(); mods.len()],
            loses: (0..mods.len()).map(|_| Vec::new()).collect(),
            beats: (0..mods.len()).map(|_| Vec::new()).collect(),
        }
    }

    pub fn add(&mut self, winner: usize, loser: usize, rival: impl Fn(i64) -> R) {
        if self.mods[winner].folder == self.mods[loser].folder {
            return;
        }
        self.beats[winner].push(rival(self.mods[loser].mod_id));
        self.loses[loser].push(rival(self.mods[winner].mod_id));
    }

    pub fn set_totals(&mut self, position: usize, totals: ConflictTotals) {
        self.totals[position] = totals;
    }

    pub fn into_standings(self) -> Vec<Standing<R>> {
        self.mods
            .iter()
            .zip(self.totals)
            .zip(self.loses.into_iter().zip(self.beats))
            .filter(|(_, (loses, beats))| !loses.is_empty() || !beats.is_empty())
            .map(|((item, totals), (mut loses, mut beats))| {
                loses.sort_by_key(|rival| Reverse(rival.weight()));
                beats.sort_by_key(|rival| Reverse(rival.weight()));
                Standing {
                    mod_id: item.mod_id,
                    totals,
                    loses,
                    beats,
                }
            })
            .collect()
    }
}

impl KeyTexts {
    pub fn insert(&mut self, fragment: &DecodedFragment, row: usize) {
        self.keys_of(&fragment.table)
            .entry(fragment.key_hash(row))
            .or_insert_with(|| fragment.key_text(row));
    }

    pub fn insert_all(&mut self, fragment: &DecodedFragment) {
        let keys = self.keys_of(&fragment.table);
        for row in 0..fragment.rows.len() {
            keys.entry(fragment.key_hash(row))
                .or_insert_with(|| fragment.key_text(row));
        }
    }

    pub fn text(&self, table: &str, key_hash: u64) -> String {
        self.texts
            .get(table)
            .and_then(|keys| keys.get(&key_hash))
            .cloned()
            .unwrap_or_else(|| format!("#{key_hash:016x}"))
    }

    fn keys_of(&mut self, table: &str) -> &mut HashMap<u64, String> {
        self.texts.entry(table.to_owned()).or_default()
    }
}

impl StableHasher {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn write_str(&mut self, text: &str) {
        self.state.update(text.as_bytes());
        self.state.update(&[TEXT_END]);
    }

    pub fn write_u64(&mut self, value: u64) {
        self.state.update(&value.to_le_bytes());
    }

    pub fn finish(&self) -> u64 {
        self.state.digest()
    }
}

impl CacheFile {
    fn path(app: &AppHandle, app_id: u32) -> Result<PathBuf, AppError> {
        Ok(app
            .path()
            .app_cache_dir()?
            .join(format!("{CACHE_NAME}-{app_id}.{CACHE_EXTENSION}")))
    }

    fn load(app: &AppHandle, app_id: u32) -> IndexedMods {
        let Ok(path) = Self::path(app, app_id) else {
            return HashMap::new();
        };
        let Ok(bytes) = fs::read(&path) else {
            return HashMap::new();
        };
        match rmp_serde::from_slice::<CacheFile>(&bytes) {
            Ok(cache) if cache.format == CACHE_FORMAT => cache
                .mods
                .into_iter()
                .map(|(folder, entry)| (folder, Arc::new(entry)))
                .collect(),
            _ => HashMap::new(),
        }
    }
}

impl<'a> CacheFileRef<'a> {
    fn new(mods: &'a IndexedMods) -> Self {
        Self {
            format: CACHE_FORMAT,
            mods: mods
                .iter()
                .map(|(folder, entry)| (folder.as_path(), entry.as_ref()))
                .collect(),
        }
    }

    fn save(&self, app: &AppHandle, app_id: u32) -> Result<(), AppError> {
        let path = CacheFile::path(app, app_id)?;
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let staging = path.with_extension(CACHE_STAGING_EXTENSION);
        let mut writer = BufWriter::new(fs::File::create(&staging)?);
        rmp_serde::encode::write(&mut writer, self)?;
        writer.flush()?;
        drop(writer);
        fs::rename(&staging, &path)?;
        Ok(())
    }
}

pub fn folder_signature(folder: &Path) -> Result<u64, AppError> {
    let mut entries: Vec<(String, u64, u64)> = Vec::new();
    let mut pending = vec![(folder.to_path_buf(), String::new())];
    while let Some((dir, prefix)) = pending.pop() {
        for entry in fs::read_dir(&dir)? {
            let entry = entry?;
            let metadata = entry.metadata()?;
            let name = format!("{prefix}{}", entry.file_name().to_string_lossy());
            if metadata.is_dir() {
                pending.push((entry.path(), format!("{name}/")));
                continue;
            }
            if !metadata.is_file() {
                continue;
            }
            let modified = metadata
                .modified()
                .ok()
                .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
                .map(|duration| duration.as_secs())
                .unwrap_or_default();
            entries.push((name, metadata.len(), modified));
        }
    }
    entries.sort();
    let mut hasher = StableHasher::new();
    for (name, len, modified) in &entries {
        hasher.write_str(name);
        hasher.write_u64(*len);
        hasher.write_u64(*modified);
    }
    Ok(hasher.finish())
}

pub fn hash_bytes(data: &[u8]) -> u64 {
    xxh3_64(data)
}

pub fn fingerprint(winner: u64, loser: u64) -> u64 {
    let mut hasher = StableHasher::new();
    hasher.write_u64(winner);
    hasher.write_u64(loser);
    hasher.finish()
}

fn poisoned() -> AppError {
    AppError::Custom("mod index lock poisoned".to_owned())
}
