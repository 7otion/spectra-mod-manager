use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::games::{ConflictRules, DuplicateKeys, FileHolder, FragmentRecords, RecordCarrier};

use super::{IndexedMod, IndexedMods, ProfileMod, fingerprint};

pub type FolderId = u32;

pub struct LibraryIndex {
    rules: &'static dyn ConflictRules,
    folders: Vec<Arc<IndexedMod>>,
    paths: Vec<PathBuf>,
    ids: HashMap<PathBuf, FolderId>,
    shared_paths: Vec<SharedPath>,
    path_index: HashMap<String, usize>,
    shared_keys: Vec<SharedKey>,
    key_index: HashMap<(String, u64), usize>,
    keys_by_folder: Vec<Vec<usize>>,
}

pub struct SharedPath {
    pub path: String,
    pub holders: Vec<Holder>,
    pub referrers: Vec<Referrer>,
}

pub struct Holder {
    pub folder: FolderId,
    pub hash: Option<u64>,
}

pub struct SharedKey {
    pub table: String,
    pub key_hash: u64,
    pub carriers: Vec<KeyCarrier>,
}

#[derive(Clone, Copy)]
pub struct KeyCarrier {
    pub folder: FolderId,
    pub fragment: u32,
    pub row: u32,
    pub row_hash: u64,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Referrer {
    pub folder: FolderId,
    pub fragment: u32,
    pub row: u32,
    pub key: Option<usize>,
}

pub struct Supersession {
    pub winner: usize,
    pub fragment: String,
    pub row: u32,
    pub table: String,
    pub key_hash: u64,
}

pub struct Profile<'a> {
    library: &'a LibraryIndex,
    mods: &'a [ProfileMod],
    positions: HashMap<FolderId, usize>,
}

#[derive(Clone, Copy)]
pub struct ProfileCarrier<'a> {
    pub position: usize,
    pub folder: FolderId,
    pub fragment: &'a FragmentRecords,
    pub row: u32,
    pub row_hash: u64,
}

pub struct FileCollision<'a> {
    pub path: &'a str,
    pub index: usize,
    pub pairs: Vec<FilePair>,
}

#[derive(Clone, Copy)]
pub struct FilePair {
    pub loser: usize,
    pub winner: usize,
    pub fingerprint: u64,
}

pub struct PairScope {
    pub own: usize,
    pub rival: Option<usize>,
    pub is_won: Option<bool>,
}

pub struct FileConflicts<'a> {
    pub collisions: Vec<FileCollision<'a>>,
    pub superseded: HashMap<String, Supersession>,
}

pub struct RecordLoss<'a> {
    pub table: &'a str,
    pub key_hash: u64,
    pub winner: ProfileCarrier<'a>,
    pub loser: ProfileCarrier<'a>,
}

#[derive(Default)]
struct PatternOwners<'a> {
    exact: HashMap<&'a str, Vec<Referrer>>,
    globs: HashMap<&'a str, HashMap<&'a str, Vec<Referrer>>>,
}

impl LibraryIndex {
    pub fn build(mods: IndexedMods, rules: &'static dyn ConflictRules) -> Self {
        let mut entries: Vec<(PathBuf, Arc<IndexedMod>)> = mods.into_iter().collect();
        entries.sort_by(|a, b| a.0.cmp(&b.0));
        let paths: Vec<PathBuf> = entries.iter().map(|(path, _)| path.clone()).collect();
        let folders: Vec<Arc<IndexedMod>> = entries.into_iter().map(|(_, entry)| entry).collect();
        let ids = paths
            .iter()
            .enumerate()
            .map(|(id, path)| (path.clone(), id as FolderId))
            .collect();

        let mut holders: HashMap<&str, Vec<Holder>> = HashMap::new();
        for (id, entry) in folders.iter().enumerate() {
            for path in &entry.index.files {
                holders.entry(path.as_str()).or_default().push(Holder {
                    folder: id as FolderId,
                    hash: entry.hashes.get(path).copied(),
                });
            }
        }
        let mut shared_paths: Vec<SharedPath> = holders
            .into_iter()
            .filter(|(_, holders)| holders.len() >= 2)
            .map(|(path, holders)| SharedPath {
                path: path.to_owned(),
                holders,
                referrers: Vec::new(),
            })
            .collect();
        shared_paths.sort_by(|a, b| a.path.cmp(&b.path));
        let path_index = shared_paths
            .iter()
            .enumerate()
            .map(|(index, shared)| (shared.path.clone(), index))
            .collect();

        let mut carriers: HashMap<(&str, u64), Vec<KeyCarrier>> = HashMap::new();
        let mut dropped: HashSet<(FolderId, u32, u32)> = HashSet::new();
        for (id, entry) in folders.iter().enumerate() {
            for (fragment_at, fragment) in entry.index.records.iter().enumerate() {
                let mut seen: HashSet<u64> = HashSet::new();
                let rows = fragment.keys.iter().zip(&fragment.rows).enumerate();
                let rows: Vec<_> = match rules.duplicate_keys() {
                    DuplicateKeys::KeepFirst => rows.collect(),
                    DuplicateKeys::KeepLast => rows.rev().collect(),
                };
                for (row, (key_hash, row_hash)) in rows {
                    if !seen.insert(*key_hash) {
                        dropped.insert((id as FolderId, fragment_at as u32, row as u32));
                        continue;
                    }
                    carriers
                        .entry((fragment.table.as_str(), *key_hash))
                        .or_default()
                        .push(KeyCarrier {
                            folder: id as FolderId,
                            fragment: fragment_at as u32,
                            row: row as u32,
                            row_hash: *row_hash,
                        });
                }
            }
        }
        let mut shared_keys: Vec<SharedKey> = carriers
            .into_iter()
            .filter(|(_, carriers)| carriers.len() >= 2)
            .map(|((table, key_hash), carriers)| SharedKey {
                table: table.to_owned(),
                key_hash,
                carriers,
            })
            .collect();
        shared_keys.sort_by(|a, b| a.table.cmp(&b.table).then(a.key_hash.cmp(&b.key_hash)));
        let key_index: HashMap<(String, u64), usize> = shared_keys
            .iter()
            .enumerate()
            .map(|(index, key)| ((key.table.clone(), key.key_hash), index))
            .collect();
        let mut keys_by_folder: Vec<Vec<usize>> = vec![Vec::new(); folders.len()];
        for (index, key) in shared_keys.iter().enumerate() {
            let mut listed: Option<FolderId> = None;
            for carrier in &key.carriers {
                if listed != Some(carrier.folder) {
                    keys_by_folder[carrier.folder as usize].push(index);
                    listed = Some(carrier.folder);
                }
            }
        }

        let mut owners = PatternOwners::default();
        for (id, entry) in folders.iter().enumerate() {
            for (fragment_at, fragment) in entry.index.records.iter().enumerate() {
                for (row, pattern) in &fragment.refs {
                    if dropped.contains(&(id as FolderId, fragment_at as u32, *row)) {
                        continue;
                    }
                    let key = fragment
                        .keys
                        .get(*row as usize)
                        .and_then(|key_hash| key_index.get(&(fragment.table.clone(), *key_hash)))
                        .copied();
                    owners.add(
                        pattern,
                        Referrer {
                            folder: id as FolderId,
                            fragment: fragment_at as u32,
                            row: *row,
                            key,
                        },
                    );
                }
            }
        }
        for shared in &mut shared_paths {
            shared.referrers =
                owners.referrers_of(rules.reference_forms(&shared.path), &shared.path);
        }

        Self {
            rules,
            folders,
            paths,
            ids,
            shared_paths,
            path_index,
            shared_keys,
            key_index,
            keys_by_folder,
        }
    }

    pub fn mods(&self) -> IndexedMods {
        self.paths
            .iter()
            .cloned()
            .zip(self.folders.iter().cloned())
            .collect()
    }

    pub fn id(&self, folder: &Path) -> Option<FolderId> {
        self.ids.get(folder).copied()
    }

    pub fn fragment(&self, folder: FolderId, fragment: u32) -> &FragmentRecords {
        &self.folders[folder as usize].index.records[fragment as usize]
    }

    pub fn shared_keys(&self) -> impl Iterator<Item = &SharedKey> {
        self.shared_keys.iter()
    }

    pub fn shared_key(&self, table: &str, key_hash: u64) -> Option<&SharedKey> {
        self.key_index
            .get(&(table.to_owned(), key_hash))
            .map(|index| &self.shared_keys[*index])
    }

    pub fn keys_of(&self, folder: FolderId) -> impl Iterator<Item = &SharedKey> {
        self.keys_by_folder[folder as usize]
            .iter()
            .map(|index| &self.shared_keys[*index])
    }

    pub fn shared_path(&self, path: &str) -> Option<usize> {
        self.path_index.get(path).copied()
    }

    pub fn indexed(&self, folder: FolderId) -> &IndexedMod {
        &self.folders[folder as usize]
    }

    pub fn file_fingerprint(&self, path: usize, winner: FolderId, loser: FolderId) -> u64 {
        let holders = &self.shared_paths[path].holders;
        let holder_of = |folder: FolderId| holders.iter().find(|holder| holder.folder == folder);
        match (holder_of(winner), holder_of(loser)) {
            (Some(winning), Some(losing)) => winning.fingerprint(losing),
            _ => fingerprint(0, 0),
        }
    }
}

impl Holder {
    fn fingerprint(&self, losing: &Holder) -> u64 {
        fingerprint(
            self.hash.unwrap_or_default(),
            losing.hash.unwrap_or_default(),
        )
    }
}

impl PairScope {
    pub fn covers(&self, winner: usize, loser: usize) -> bool {
        let (other, is_won) = if winner == self.own {
            (loser, true)
        } else if loser == self.own {
            (winner, false)
        } else {
            return false;
        };
        self.rival.is_none_or(|rival| rival == other)
            && self.is_won.is_none_or(|wanted| wanted == is_won)
    }
}

impl<'a> ProfileCarrier<'a> {
    fn contender(&self) -> RecordCarrier<'a> {
        RecordCarrier {
            name: self.fragment.name(),
            path: &self.fragment.path,
            position: self.position,
        }
    }
}

impl RecordLoss<'_> {
    pub fn fingerprint(&self) -> u64 {
        fingerprint(self.winner.row_hash, self.loser.row_hash)
    }
}

impl<'a> Profile<'a> {
    pub fn new(library: &'a LibraryIndex, mods: &'a [ProfileMod]) -> Self {
        let mut positions = HashMap::new();
        for (position, item) in mods.iter().enumerate() {
            if let Some(id) = library.id(&item.folder) {
                positions.entry(id).or_insert(position);
            }
        }
        Self {
            library,
            mods,
            positions,
        }
    }

    pub fn mods(&self) -> &'a [ProfileMod] {
        self.mods
    }

    pub fn len(&self) -> usize {
        self.mods.len()
    }

    pub fn mod_id(&self, position: usize) -> i64 {
        self.mods[position].mod_id
    }

    pub fn folder_of(&self, position: usize) -> &'a Path {
        &self.mods[position].folder
    }

    pub fn position_of(&self, folder: FolderId) -> Option<usize> {
        self.positions.get(&folder).copied()
    }

    pub fn indexed_mod_ids(&self) -> HashSet<i64> {
        self.positions
            .values()
            .map(|position| self.mod_id(*position))
            .collect()
    }

    pub fn schema_stamp(&self) -> Option<u64> {
        self.positions
            .keys()
            .filter_map(|folder| self.library.indexed(*folder).schema_stamp)
            .max()
    }

    pub fn file_conflicts(&self, keep: impl Fn(&FileCollision) -> bool) -> FileConflicts<'a> {
        let collisions: Vec<FileCollision<'a>> = self
            .file_collisions()
            .into_iter()
            .filter(|collision| keep(collision))
            .collect();
        let indices: Vec<usize> = collisions.iter().map(|collision| collision.index).collect();
        let superseded = self.supersessions(&indices);
        FileConflicts {
            collisions,
            superseded,
        }
    }

    pub fn file_collisions(&self) -> Vec<FileCollision<'a>> {
        self.library
            .shared_paths
            .iter()
            .enumerate()
            .filter_map(|(index, shared)| {
                let mut holders: Vec<(usize, &Holder)> = shared
                    .holders
                    .iter()
                    .filter_map(|holder| Some((self.position_of(holder.folder)?, holder)))
                    .collect();
                if holders.len() < 2 {
                    return None;
                }
                holders.sort_by(|(a, _), (b, _)| self.compare_holders(*a, *b));
                let mut pairs = Vec::new();
                for (i, (loser, losing)) in holders.iter().enumerate() {
                    for (winner, winning) in &holders[i + 1..] {
                        let is_identical = matches!(
                            (losing.hash, winning.hash),
                            (Some(left), Some(right)) if left == right
                        );
                        if !is_identical {
                            pairs.push(FilePair {
                                loser: *loser,
                                winner: *winner,
                                fingerprint: winning.fingerprint(losing),
                            });
                        }
                    }
                }
                if pairs.is_empty() {
                    return None;
                }
                Some(FileCollision {
                    path: &shared.path,
                    index,
                    pairs,
                })
            })
            .collect()
    }

    pub fn carriers(&self, key: &'a SharedKey) -> Vec<ProfileCarrier<'a>> {
        let mut list: Vec<ProfileCarrier<'a>> = key
            .carriers
            .iter()
            .filter_map(|carrier| {
                Some(ProfileCarrier {
                    position: self.position_of(carrier.folder)?,
                    folder: carrier.folder,
                    fragment: self.library.fragment(carrier.folder, carrier.fragment),
                    row: carrier.row,
                    row_hash: carrier.row_hash,
                })
            })
            .collect();
        let rules = self.library.rules;
        list.sort_by(|a, b| rules.compare_carriers(&b.contender(), &a.contender()));
        list
    }

    pub fn compare_holders(&self, a: usize, b: usize) -> Ordering {
        self.library
            .rules
            .compare_holders(&FileHolder { position: a }, &FileHolder { position: b })
    }

    pub fn record_losses(&self, keys: impl Iterator<Item = &'a SharedKey>) -> Vec<RecordLoss<'a>> {
        keys.flat_map(|key| self.key_losses(key)).collect()
    }

    pub fn key_losses(&self, key: &'a SharedKey) -> Vec<RecordLoss<'a>> {
        self.losses_among(key, &self.carriers(key))
    }

    pub fn losses_among(
        &self,
        key: &'a SharedKey,
        carriers: &[ProfileCarrier<'a>],
    ) -> Vec<RecordLoss<'a>> {
        let Some(winner) = carriers.first().copied() else {
            return Vec::new();
        };
        let mut counted: HashSet<usize> = HashSet::new();
        carriers[1..]
            .iter()
            .filter(|loser| {
                loser.position != winner.position
                    && loser.row_hash != winner.row_hash
                    && counted.insert(loser.position)
            })
            .map(|loser| RecordLoss {
                table: &key.table,
                key_hash: key.key_hash,
                winner,
                loser: *loser,
            })
            .collect()
    }

    pub fn supersessions(&self, collisions: &[usize]) -> HashMap<String, Supersession> {
        let mut superseded = HashMap::new();
        for index in collisions {
            let shared = &self.library.shared_paths[*index];
            let mut reason: Option<(usize, &SharedKey, ProfileCarrier<'a>)> = None;
            let mut is_survived = false;
            for referrer in &shared.referrers {
                if self.position_of(referrer.folder).is_none() {
                    continue;
                }
                let Some(key) = referrer.key.map(|key| &self.library.shared_keys[key]) else {
                    is_survived = true;
                    break;
                };
                let carriers = self.carriers(key);
                let winner = carriers[0];
                if winner.folder == referrer.folder
                    && winner.row == referrer.row
                    && std::ptr::eq(
                        winner.fragment,
                        self.library.fragment(referrer.folder, referrer.fragment),
                    )
                {
                    is_survived = true;
                    break;
                }
                let candidate = (winner.position, key.table.as_str(), key.key_hash);
                if reason.as_ref().is_none_or(|(position, kept, _)| {
                    candidate < (*position, kept.table.as_str(), kept.key_hash)
                }) {
                    reason = Some((winner.position, key, winner));
                }
            }
            if is_survived {
                continue;
            }
            if let Some((position, key, winner)) = reason {
                superseded.insert(
                    shared.path.clone(),
                    Supersession {
                        winner: position,
                        fragment: winner.fragment.path.clone(),
                        row: winner.row,
                        table: key.table.clone(),
                        key_hash: key.key_hash,
                    },
                );
            }
        }
        superseded
    }
}

impl<'a> PatternOwners<'a> {
    fn add(&mut self, pattern: &'a str, referrer: Referrer) {
        let owners = match pattern.find('*') {
            Some(star) => self
                .globs
                .entry(directory_of(&pattern[..star]))
                .or_default()
                .entry(pattern)
                .or_default(),
            None => self.exact.entry(pattern).or_default(),
        };
        owners.push(referrer);
    }

    fn referrers_of(&self, forms: Vec<&str>, path: &str) -> Vec<Referrer> {
        let mut found: Vec<Referrer> = Vec::new();
        let mut seen: HashSet<Referrer> = HashSet::new();
        let exact = forms
            .into_iter()
            .filter_map(|text| self.exact.get(text))
            .flatten();
        let globs = ancestors_of(path)
            .filter_map(|directory| self.globs.get(directory))
            .flat_map(|patterns| {
                patterns
                    .iter()
                    .filter(|(pattern, _)| glob_matches(pattern, path))
                    .flat_map(|(_, owners)| owners)
            });
        for referrer in exact.chain(globs) {
            if seen.insert(*referrer) {
                found.push(*referrer);
            }
        }
        found
    }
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
