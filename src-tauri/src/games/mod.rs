use std::borrow::Cow;
use std::cmp::Ordering;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

pub use crate::archive::Entry as SourceEntry;
use crate::conflicts::StableHasher;
use crate::error::AppError;
use crate::load_order::SortItem;

pub mod check_game_folder;
pub mod detect_games;
mod detection;
pub mod installed_game_version;
pub mod list_games;
mod total_war;

const KEY_TEXT_SEPARATOR: &str = " · ";
const CANONICAL_FLOAT_LIMIT: f64 = 1e15;

#[derive(Clone, Copy, Serialize)]
pub struct GameInfo {
    pub app_id: u32,
    pub family: &'static str,
    pub series: &'static str,
    pub title: &'static str,
    pub name: &'static str,
    pub cover: &'static str,
    pub nexus_domain: &'static str,
    pub sources: &'static [ModSource],
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ModSource {
    Workshop,
    Nexus,
    Local,
}

impl GameInfo {
    pub fn has_source(&self, source: ModSource) -> bool {
        self.sources.contains(&source)
    }
}

#[derive(Clone, Copy, Serialize)]
pub struct Editor {
    pub id: &'static str,
    pub name: &'static str,
}

#[derive(Deserialize)]
pub struct LaunchMod {
    pub folder: PathBuf,
    pub game_files: Vec<String>,
}

pub struct ModInfo {
    pub game_files: Vec<String>,
    pub title: String,
    pub preview_file: Option<PathBuf>,
    pub size_bytes: u64,
    pub problem: Option<ModProblem>,
}

#[derive(Clone, Copy)]
pub enum ModProblem {
    NotDownloaded,
    UnreadableFolder,
    Game(&'static str),
}

#[derive(Serialize, Deserialize, Clone)]
pub struct RequiredMod {
    pub game_file: String,
    pub title: String,
}

pub struct ModContents {
    pub files: Vec<String>,
    pub dependencies: Vec<RequiredMod>,
    pub fragments: Vec<DecodedFragment>,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct ModIndex {
    pub files: Vec<String>,
    pub dependencies: Vec<RequiredMod>,
    pub records: Vec<FragmentRecords>,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct FragmentRecords {
    pub path: String,
    pub table: String,
    pub keys: Vec<u64>,
    pub rows: Vec<u64>,
    pub refs: Vec<(u32, String)>,
}

pub struct DecodedFragment {
    pub path: String,
    pub table: String,
    pub columns: Vec<String>,
    pub defaults: Vec<Option<String>>,
    pub numeric: Vec<bool>,
    pub key_columns: Vec<usize>,
    pub rows: Vec<Vec<String>>,
    pub refs: Vec<Vec<String>>,
}

pub struct SchemaSource {
    pub file: String,
    pub url: String,
}

pub struct SaveReading<'a> {
    pub install_path: &'a Path,
    pub cache: &'a Path,
    pub schema: Option<&'a Path>,
    pub mod_folders: &'a HashMap<String, PathBuf>,
}

#[derive(Serialize)]
pub struct SaveDetails {
    pub save_name: String,
    pub saved_at: i64,
    pub is_autosave: bool,
    pub game_version: String,
    pub mods: Vec<SaveMod>,
    pub extra: serde_json::Value,
}

#[derive(Serialize)]
pub struct SaveMod {
    pub game_ref: String,
    pub steam_ref: Option<String>,
    pub is_order_known: bool,
}

struct RowHasher<'a> {
    fragment: &'a DecodedFragment,
    order: Vec<usize>,
    defaults: Vec<Option<Cow<'a, str>>>,
}

#[derive(Serialize)]
pub struct InstallInputs {
    pub extensions: &'static [&'static str],
    pub folders: bool,
}

#[derive(Clone, Serialize)]
pub struct Candidate {
    pub id: String,
    pub name: String,
    pub identity: Fact,
    pub facts: Vec<Fact>,
    pub size_bytes: u64,
    pub entries: Vec<String>,
    pub problem: Option<String>,
}

#[derive(Clone, Serialize)]
pub struct Fact {
    pub label: &'static str,
    pub value: String,
}

#[derive(Serialize)]
pub struct Installable {
    pub candidates: Vec<Candidate>,
    pub selection: Selection,
    pub identities_can_coexist: bool,
}

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Selection {
    Single,
    #[allow(dead_code)]
    Multiple,
}

pub struct RecordCarrier<'a> {
    pub name: &'a str,
    pub path: &'a str,
    pub position: usize,
}

pub struct FileHolder {
    pub position: usize,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum DuplicateKeys {
    KeepFirst,
    #[allow(dead_code)]
    KeepLast,
}

pub trait ConflictRules: Sync {
    fn compare_carriers(&self, a: &RecordCarrier, b: &RecordCarrier) -> Ordering;

    fn compare_holders(&self, a: &FileHolder, b: &FileHolder) -> Ordering;

    fn duplicate_keys(&self) -> DuplicateKeys;

    fn reference_forms<'p>(&self, path: &'p str) -> Vec<&'p str>;
}

pub trait GameSupport: Sync {
    fn info(&self) -> GameInfo;

    fn conflict_rules(&self) -> &'static dyn ConflictRules;

    fn install_inputs(&self) -> InstallInputs;

    fn find_installable(&self, entries: &[SourceEntry]) -> Installable;

    fn nothing_installable_key(&self) -> &'static str;

    fn mods_folder_name(&self) -> &'static str;

    fn holds_game(&self, path: &Path) -> bool;

    fn mod_info(&self, folder: &Path) -> Result<ModInfo, AppError>;

    fn index_mod(&self, folder: &Path, schema: Option<&Path>) -> Result<ModContents, AppError>;

    fn decode_records(
        &self,
        folder: &Path,
        schema: Option<&Path>,
    ) -> Result<Vec<DecodedFragment>, AppError>;

    fn decode_fragment(
        &self,
        folder: &Path,
        path: &str,
        schema: Option<&Path>,
    ) -> Result<Option<DecodedFragment>, AppError>;

    fn schema_source(&self) -> Option<SchemaSource>;

    fn validate_schema(&self, path: &Path) -> Result<usize, AppError>;

    fn hash_mod_files(
        &self,
        folder: &Path,
        paths: &[String],
    ) -> Result<HashMap<String, u64>, AppError>;

    fn local_source_ref(&self, folder_name: &str) -> String;

    fn ignored_steam_tags(&self) -> &'static [&'static str];

    fn process_name(&self) -> &'static str;

    fn saves_folder(&self, roaming: &Path) -> PathBuf;

    fn save_extension(&self) -> &'static str;

    fn read_saves(
        &self,
        reading: &SaveReading,
        saves: &[PathBuf],
    ) -> Vec<Result<SaveDetails, AppError>>;

    fn read_save_slow_extra(
        &self,
        reading: &SaveReading,
        save: &Path,
    ) -> Result<serde_json::Value, AppError>;

    fn installed_version(&self, install_path: &Path) -> Option<String>;

    fn sort_order(&self, items: &[SortItem]) -> Vec<SortItem>;

    fn launch(
        &self,
        install_path: &Path,
        mods: &[LaunchMod],
        save: Option<&str>,
    ) -> Result<(), AppError>;

    fn editor(&self) -> Option<Editor>;

    fn editor_file(&self, folder: &Path) -> Result<PathBuf, AppError>;
}

pub static GAMES: [&dyn GameSupport; 3] = [
    &total_war::WARHAMMER_3,
    &total_war::WARHAMMER_2,
    &total_war::THREE_KINGDOMS,
];

pub fn find(app_id: u32) -> Result<&'static dyn GameSupport, AppError> {
    for game in GAMES {
        if game.info().app_id == app_id {
            return Ok(game);
        }
    }
    Err(AppError::Custom(format!(
        "App {app_id} isn't a supported game."
    )))
}

impl ModProblem {
    pub fn code(self) -> &'static str {
        match self {
            Self::NotDownloaded => "not_downloaded",
            Self::UnreadableFolder => "unreadable_folder",
            Self::Game(code) => code,
        }
    }
}

impl Serialize for ModProblem {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.code())
    }
}

impl From<ModContents> for ModIndex {
    fn from(contents: ModContents) -> Self {
        Self {
            files: contents.files,
            dependencies: contents.dependencies,
            records: contents
                .fragments
                .iter()
                .map(FragmentRecords::from)
                .collect(),
        }
    }
}

impl FragmentRecords {
    pub fn name(&self) -> &str {
        self.path.rsplit('/').next().unwrap_or(&self.path)
    }
}

impl From<&DecodedFragment> for FragmentRecords {
    fn from(fragment: &DecodedFragment) -> Self {
        let hasher = RowHasher::new(fragment);
        let rows = 0..fragment.rows.len();
        Self {
            path: fragment.path.clone(),
            table: fragment.table.clone(),
            keys: rows.clone().map(|row| fragment.key_hash(row)).collect(),
            rows: rows.map(|row| hasher.hash(row)).collect(),
            refs: fragment
                .refs
                .iter()
                .enumerate()
                .flat_map(|(row, refs)| refs.iter().map(move |path| (row as u32, path.clone())))
                .collect(),
        }
    }
}

impl DecodedFragment {
    pub fn key_cells(&self, row: usize) -> impl Iterator<Item = &str> {
        let cells = &self.rows[row];
        let is_whole_row = self.key_columns.is_empty();
        let count = if is_whole_row {
            cells.len()
        } else {
            self.key_columns.len()
        };
        (0..count).filter_map(move |at| {
            let column = if is_whole_row {
                at
            } else {
                self.key_columns[at]
            };
            cells.get(column).map(String::as_str)
        })
    }

    pub fn key_hash(&self, row: usize) -> u64 {
        let mut hasher = StableHasher::new();
        for cell in self.key_cells(row) {
            hasher.write_str(cell);
        }
        hasher.finish()
    }

    pub fn key_text(&self, row: usize) -> String {
        self.key_cells(row)
            .collect::<Vec<_>>()
            .join(KEY_TEXT_SEPARATOR)
    }

    pub fn find_row(&self, row: usize, key_hash: u64) -> Option<usize> {
        if row < self.rows.len() && self.key_hash(row) == key_hash {
            return Some(row);
        }
        (0..self.rows.len()).find(|at| self.key_hash(*at) == key_hash)
    }

    pub fn canonical_cell(value: &str, is_numeric: bool) -> Cow<'_, str> {
        if !is_numeric {
            return Cow::Borrowed(value);
        }
        let trimmed = value.trim();
        if is_canonical_integer(trimmed) {
            return Cow::Borrowed(trimmed);
        }
        if let Ok(integer) = trimmed.parse::<i64>() {
            return Cow::Owned(integer.to_string());
        }
        match trimmed.parse::<f64>() {
            Ok(number) if number.is_finite() => {
                if number.fract() == 0.0 && number.abs() < CANONICAL_FLOAT_LIMIT {
                    Cow::Owned(format!("{}", number as i64))
                } else {
                    let text = format!("{number:.6}");
                    Cow::Owned(text.trim_end_matches('0').trim_end_matches('.').to_owned())
                }
            }
            _ => Cow::Borrowed(trimmed),
        }
    }

    fn canonical<'v>(&self, column: usize, value: &'v str) -> Cow<'v, str> {
        Self::canonical_cell(value, self.numeric.get(column).copied().unwrap_or(false))
    }
}

impl<'a> RowHasher<'a> {
    fn new(fragment: &'a DecodedFragment) -> Self {
        let mut order: Vec<usize> = (0..fragment.columns.len()).collect();
        order.sort_by(|a, b| fragment.columns[*a].cmp(&fragment.columns[*b]));
        let defaults = fragment
            .defaults
            .iter()
            .enumerate()
            .map(|(column, default)| {
                default
                    .as_deref()
                    .map(|default| fragment.canonical(column, default))
            })
            .collect();
        Self {
            fragment,
            order,
            defaults,
        }
    }

    fn hash(&self, row: usize) -> u64 {
        let cells = &self.fragment.rows[row];
        let mut hasher = StableHasher::new();
        for column in &self.order {
            let Some(value) = cells.get(*column) else {
                continue;
            };
            let value = self.fragment.canonical(*column, value);
            if self.is_default(*column, &value) {
                continue;
            }
            hasher.write_str(&self.fragment.columns[*column]);
            hasher.write_str(&value);
        }
        hasher.finish()
    }

    fn is_default(&self, column: usize, value: &str) -> bool {
        match self.defaults.get(column).and_then(Option::as_deref) {
            Some(default) => default == value,
            None => value.is_empty(),
        }
    }
}

fn is_canonical_integer(text: &str) -> bool {
    let digits = text.strip_prefix('-').unwrap_or(text);
    if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return false;
    }
    if digits == "0" {
        return digits.len() == text.len();
    }
    !digits.starts_with('0') && digits.len() < 19
}
