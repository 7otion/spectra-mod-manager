use std::cmp::Ordering;

use crate::games::{ConflictRules, DuplicateKeys, FileHolder, RecordCarrier};

pub struct TotalWarRules;

pub static RULES: TotalWarRules = TotalWarRules;

impl ConflictRules for TotalWarRules {
    fn compare_carriers(&self, a: &RecordCarrier, b: &RecordCarrier) -> Ordering {
        b.name
            .cmp(a.name)
            .then(a.position.cmp(&b.position))
            .then(b.path.cmp(a.path))
    }

    fn compare_holders(&self, a: &FileHolder, b: &FileHolder) -> Ordering {
        a.position.cmp(&b.position)
    }

    fn duplicate_keys(&self) -> DuplicateKeys {
        DuplicateKeys::KeepFirst
    }

    fn reference_forms<'p>(&self, path: &'p str) -> Vec<&'p str> {
        vec![path, stem_of(path), without_extension(path)]
    }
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
