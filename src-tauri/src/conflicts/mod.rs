use std::cmp::{Ordering, Reverse};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::UNIX_EPOCH;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use crate::error::AppError;
use crate::games::{DecodedFragment, FragmentRecords, ModIndex};

pub mod conflict_files;
pub mod index_mods;
pub mod profile_conflicts;
pub mod profile_record_conflicts;
pub mod record_rows;
pub mod record_tree;

const CACHE_FORMAT: u32 = 9;
const CACHE_NAME: &str = "mod-index";
const CACHE_EXTENSION: &str = "bin";
const CACHE_STAGING_EXTENSION: &str = "bin.tmp";

pub type IndexedMods = HashMap<PathBuf, Arc<IndexedMod>>;

type Reason<'a> = (usize, &'a str, u64);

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

pub struct Carrier<'a> {
    pub position: usize,
    pub fragment: &'a FragmentRecords,
    pub row: u32,
    pub row_hash: u64,
}

pub struct RecordIndex<'a> {
    carriers: HashMap<(&'a str, u64), Vec<Carrier<'a>>>,
}

pub struct Supersession {
    pub winner: usize,
    pub fragment: String,
    pub row: u32,
    pub table: String,
    pub key_hash: u64,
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
    games: Mutex<HashMap<u32, Arc<IndexedMods>>>,
}

#[derive(Default)]
struct References<'a> {
    exact: HashMap<&'a str, Reason<'a>>,
    globs: HashMap<&'a str, HashMap<&'a str, Reason<'a>>>,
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
        read: impl FnOnce(&IndexedMods) -> T,
    ) -> Result<T, AppError> {
        let mods = self.snapshot(app, app_id)?;
        Ok(read(&mods))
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
        let mut games = self.games.lock().map_err(|_| poisoned())?;
        games.insert(app_id, Arc::new(mods));
        Ok(())
    }

    fn snapshot(&self, app: &AppHandle, app_id: u32) -> Result<Arc<IndexedMods>, AppError> {
        let mut games = self.games.lock().map_err(|_| poisoned())?;
        let mods = games
            .entry(app_id)
            .or_insert_with(|| Arc::new(CacheFile::load(app, app_id)));
        Ok(mods.clone())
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

impl<'a> RecordIndex<'a> {
    pub fn new(mods: &[ProfileMod], index: &'a IndexedMods) -> Self {
        Self::filtered(mods, index, |_, _| true)
    }

    pub fn of_keys(
        mods: &[ProfileMod],
        index: &'a IndexedMods,
        keys: &HashSet<(&str, u64)>,
    ) -> Self {
        Self::filtered(mods, index, |table, key_hash| {
            keys.contains(&(table, key_hash))
        })
    }

    pub fn of_key(mods: &[ProfileMod], index: &'a IndexedMods, table: &str, key_hash: u64) -> Self {
        Self::filtered(mods, index, |candidate, candidate_hash| {
            candidate_hash == key_hash && candidate == table
        })
    }

    pub fn carriers(&self, table: &'a str, key_hash: u64) -> &[Carrier<'a>] {
        self.carriers
            .get(&(table, key_hash))
            .map_or(&[], Vec::as_slice)
    }

    pub fn contested(&self) -> impl Iterator<Item = (&'a str, u64, &[Carrier<'a>])> {
        self.carriers
            .iter()
            .filter(|(_, carriers)| {
                carriers
                    .iter()
                    .any(|carrier| carrier.position != carriers[0].position)
            })
            .map(|((table, key_hash), carriers)| (*table, *key_hash, carriers.as_slice()))
    }

    pub fn supersessions(&self, paths: &HashSet<&str>) -> HashMap<String, Supersession> {
        let mut surviving = References::default();
        let mut losing = References::default();
        for ((table, key_hash), carriers) in &self.carriers {
            let winner = &carriers[0];
            let reason = (winner.position, *table, *key_hash);
            for (_, pattern) in winner.fragment.refs_of(winner.row) {
                surviving.add(pattern, reason);
            }
            for loser in &carriers[1..] {
                for (_, pattern) in loser.fragment.refs_of(loser.row) {
                    losing.add(pattern, reason);
                }
            }
        }
        paths
            .iter()
            .filter_map(|path| {
                let stem = stem_of(path);
                if surviving.find(path, stem).is_some() {
                    return None;
                }
                let (_, table, key_hash) = losing.find(path, stem)?;
                let winner = &self.carriers(table, key_hash)[0];
                Some((
                    (*path).to_owned(),
                    Supersession {
                        winner: winner.position,
                        fragment: winner.fragment.path.clone(),
                        row: winner.row,
                        table: table.to_owned(),
                        key_hash,
                    },
                ))
            })
            .collect()
    }

    fn filtered(
        mods: &[ProfileMod],
        index: &'a IndexedMods,
        keep: impl Fn(&str, u64) -> bool,
    ) -> Self {
        let mut carriers: HashMap<(&'a str, u64), Vec<Carrier<'a>>> = HashMap::new();
        for (position, item) in mods.iter().enumerate() {
            let Some(entry) = index.get(&item.folder) else {
                continue;
            };
            for fragment in &entry.index.records {
                for (row, (key_hash, row_hash)) in
                    fragment.keys.iter().zip(&fragment.rows).enumerate()
                {
                    if !keep(&fragment.table, *key_hash) {
                        continue;
                    }
                    carriers
                        .entry((fragment.table.as_str(), *key_hash))
                        .or_default()
                        .push(Carrier {
                            position,
                            fragment,
                            row: row as u32,
                            row_hash: *row_hash,
                        });
                }
            }
        }
        for list in carriers.values_mut() {
            list.sort_by(|a, b| {
                a.fragment
                    .name()
                    .cmp(b.fragment.name())
                    .then(b.position.cmp(&a.position))
                    .then(a.fragment.path.cmp(&b.fragment.path))
            });
            list.dedup_by(|later, earlier| {
                later.position == earlier.position && later.fragment.path == earlier.fragment.path
            });
        }
        Self { carriers }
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

impl<'a> References<'a> {
    fn add(&mut self, pattern: &'a str, reason: Reason<'a>) {
        let reasons = match pattern.find('*') {
            Some(star) => self
                .globs
                .entry(directory_of(&pattern[..star]))
                .or_default(),
            None => &mut self.exact,
        };
        reasons
            .entry(pattern)
            .and_modify(|kept| {
                if reason < *kept {
                    *kept = reason;
                }
            })
            .or_insert(reason);
    }

    fn find(&self, path: &str, stem: &str) -> Option<Reason<'a>> {
        let exact = [path, stem, without_extension(path)]
            .into_iter()
            .filter_map(|text| self.exact.get(text).copied());
        let globs = ancestors_of(path)
            .filter_map(|directory| self.globs.get(directory))
            .flat_map(|patterns| {
                patterns
                    .iter()
                    .filter(|(pattern, _)| glob_matches(pattern, path))
                    .map(|(_, reason)| *reason)
            });
        exact.chain(globs).min()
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

fn glob_matches(pattern: &str, text: &str) -> bool {
    let (Some(first), Some(last)) = (pattern.find('*'), pattern.rfind('*')) else {
        return pattern == text;
    };
    let (head, tail) = (&pattern[..first], &pattern[last + 1..]);
    if text.len() < head.len() + tail.len() || !text.starts_with(head) || !text.ends_with(tail) {
        return false;
    }
    let mut rest = &text[head.len()..text.len() - tail.len()];
    if first == last {
        return true;
    }
    for part in pattern[first + 1..last]
        .split('*')
        .filter(|part| !part.is_empty())
    {
        let Some(at) = rest.find(part) else {
            return false;
        };
        rest = &rest[at + part.len()..];
    }
    true
}

fn directory_of(prefix: &str) -> &str {
    prefix.rfind('/').map_or("", |slash| &prefix[..slash])
}

fn ancestors_of(path: &str) -> impl Iterator<Item = &str> {
    std::iter::once("").chain(
        path.match_indices('/')
            .map(move |(slash, _)| &path[..slash]),
    )
}

fn stem_of(path: &str) -> &str {
    let name = path.rsplit('/').next().unwrap_or(path);
    name.rsplit_once('.').map_or(name, |(stem, _)| stem)
}

fn without_extension(path: &str) -> &str {
    let name_at = path.rfind('/').map_or(0, |slash| slash + 1);
    match path[name_at..].rfind('.') {
        Some(dot) => &path[..name_at + dot],
        None => path,
    }
}

fn poisoned() -> AppError {
    AppError::Custom("mod index lock poisoned".to_owned())
}
