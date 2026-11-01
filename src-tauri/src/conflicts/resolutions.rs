use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

const RECORD_ITEM_SEPARATOR: char = ':';

#[derive(Deserialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ConflictKind {
    Files,
    Records,
}

#[derive(Deserialize)]
pub struct Resolution {
    id: i64,
    kind: ConflictKind,
    winner_mod_id: i64,
    loser_mod_id: i64,
    item: String,
    fingerprint: String,
}

#[derive(Serialize)]
pub struct ResolutionItem {
    winner_mod_id: i64,
    loser_mod_id: i64,
    item: String,
    fingerprint: String,
}

#[derive(Serialize, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Resolved,
    Live,
    Changed,
}

struct Entry {
    id: i64,
    fingerprint: u64,
}

#[derive(Default)]
pub struct Resolutions {
    files: HashMap<(i64, i64), HashMap<String, Entry>>,
    records: HashMap<(i64, i64, u64), Vec<(String, Entry)>>,
    pairs: Vec<(i64, i64, i64)>,
    matched: HashSet<i64>,
    resolved: HashSet<i64>,
}

#[derive(Serialize)]
pub struct ResolutionOutcome {
    matched: Vec<i64>,
    resolved: Vec<i64>,
    unmatched: Vec<i64>,
}

impl Resolutions {
    pub fn new(rows: Vec<Resolution>) -> Self {
        let mut resolutions = Self::default();
        for row in rows {
            let Ok(fingerprint) = u64::from_str_radix(&row.fingerprint, 16) else {
                continue;
            };
            let entry = Entry {
                id: row.id,
                fingerprint,
            };
            let pair = (row.winner_mod_id, row.loser_mod_id);
            resolutions.pairs.push((row.id, pair.0, pair.1));
            match row.kind {
                ConflictKind::Files => {
                    resolutions
                        .files
                        .entry(pair)
                        .or_default()
                        .insert(row.item, entry);
                }
                ConflictKind::Records => {
                    let Some((table, key_hash)) = row.item.rsplit_once(RECORD_ITEM_SEPARATOR)
                    else {
                        continue;
                    };
                    let Ok(key_hash) = key_hash.parse::<u64>() else {
                        continue;
                    };
                    resolutions
                        .records
                        .entry((pair.0, pair.1, key_hash))
                        .or_default()
                        .push((table.to_owned(), entry));
                }
            }
        }
        resolutions
    }

    pub fn file(&mut self, winner: i64, loser: i64, path: &str, fingerprint: u64) -> Status {
        let entry = self
            .files
            .get(&(winner, loser))
            .and_then(|items| items.get(path));
        self.status(
            entry.map(|entry| (entry.id, entry.fingerprint)),
            fingerprint,
        )
    }

    pub fn keep_file(&mut self, winner: i64, loser: i64, path: &str) {
        if let Some(entry) = self
            .files
            .get(&(winner, loser))
            .and_then(|items| items.get(path))
        {
            self.matched.insert(entry.id);
        }
    }

    pub fn record(
        &mut self,
        winner: i64,
        loser: i64,
        table: &str,
        key_hash: u64,
        fingerprint: u64,
    ) -> Status {
        let entry = self
            .records
            .get(&(winner, loser, key_hash))
            .and_then(|entries| entries.iter().find(|(name, _)| name == table))
            .map(|(_, entry)| (entry.id, entry.fingerprint));
        self.status(entry, fingerprint)
    }

    pub fn into_outcome(self, indexed_mod_ids: &HashSet<i64>) -> ResolutionOutcome {
        let unmatched = self
            .pairs
            .iter()
            .filter(|(id, winner, loser)| {
                !self.matched.contains(id)
                    && indexed_mod_ids.contains(winner)
                    && indexed_mod_ids.contains(loser)
            })
            .map(|(id, _, _)| *id)
            .collect();
        ResolutionOutcome {
            matched: self.matched.into_iter().collect(),
            resolved: self.resolved.into_iter().collect(),
            unmatched,
        }
    }

    fn status(&mut self, entry: Option<(i64, u64)>, fingerprint: u64) -> Status {
        let Some((id, stored)) = entry else {
            return Status::Live;
        };
        self.matched.insert(id);
        if stored == fingerprint {
            self.resolved.insert(id);
            Status::Resolved
        } else {
            Status::Changed
        }
    }
}

impl ResolutionItem {
    pub fn file(winner: i64, loser: i64, path: &str, fingerprint: u64) -> Self {
        Self::new(winner, loser, path.to_owned(), fingerprint)
    }

    pub fn record(winner: i64, loser: i64, table: &str, key_hash: u64, fingerprint: u64) -> Self {
        Self::new(
            winner,
            loser,
            format!("{table}{RECORD_ITEM_SEPARATOR}{key_hash}"),
            fingerprint,
        )
    }

    fn new(winner: i64, loser: i64, item: String, fingerprint: u64) -> Self {
        Self {
            winner_mod_id: winner,
            loser_mod_id: loser,
            item,
            fingerprint: format!("{fingerprint:016x}"),
        }
    }
}
