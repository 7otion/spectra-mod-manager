use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::{BufReader, BufWriter, Cursor, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::UNIX_EPOCH;

use image::codecs::jpeg::JpegEncoder;
use image::{ExtendedColorType, ImageEncoder};
use rayon::prelude::*;
use rpfm_lib::compression::Decompressible;
use rpfm_lib::files::esf::{ESF, NodeType, RecordNode};
use rpfm_lib::files::pack::Pack;
use rpfm_lib::files::{Container, Decodeable, DecodeableExtraData, FileType, RFileDecoded};
use rpfm_lib::games::GameInfo as RpfmGameInfo;
use serde::{Deserialize, Serialize};

use super::{TotalWar, load_schema, rpfm_game};
use crate::error::AppError;
use crate::games::{GameSupport, SaveDetails, SaveMod, SaveReading};
use crate::paths::file_name_string;
use crate::time::unix_from_utc;

const IS_RECORD: u8 = 0b1000_0000;
const HAS_NESTED_BLOCKS: u8 = 0b0100_0000;
const HAS_NON_OPTIMIZED_INFO: u8 = 0b0010_0000;
const BOOL: u8 = 0x01;
const ASCII: u8 = 0x0f;
const BOOL_TRUE: u8 = 0x12;
const BOOL_FALSE: u8 = 0x13;
const ESF_HEAD_BYTES: u64 = 16;
const HEADER_RECORDS: [&str; 2] = ["BUILD", "SAVE_GAME_HEADER"];
const HEADER_RECORD: &str = "SAVE_GAME_HEADER";
const ENV_RECORD: &str = "CAMPAIGN_ENV";
const COMPRESSED_RECORD: &str = "COMPRESSED_DATA";
const SESSION_RECORD: &str = "GAME_PERSISTENT_SESSION_ID";
const TIMESTAMP_RECORD: &str = "SAVE_GAME_HEADER_TIMESTAMP";
const MAPS_RECORD: &str = "MAPS";
const MOD_HISTORY_RECORD: &str = "mod_history_block_name";
const CAMPAIGN_PACK_REF: &str = "campaigns";
const IRONMAN_MODE: u32 = 3;
const MAP_QUALITY: u8 = 85;
const MAPS_FOLDER: &str = "maps";
const FACTIONS_FOLDER: &str = "factions";
const PORTRAIT_FILE: &str = "portrait.png";
const FLAG_FILE: &str = "flag-256.png";
const FLAG_SMALL_FILE: &str = "flag-64.png";
const FLAG_SOURCE: &str = "mon_256.png";
const FLAG_SMALL_SOURCE: &str = "mon_64.png";
const NOT_FOUND_MARKER: &str = "not-found";
const STAGING_EXTENSION: &str = "staging";
const TEXTS_FORMAT: u32 = 2;
const LANGUAGE_FILE: &str = "data/language.txt";
const DEFAULT_LANGUAGE: &str = "en";
const CAMPAIGN_NAMES: &str = "campaigns_onscreen_name_";
const REGION_NAMES: &str = "regions_onscreen_";
const RACE_NAMES: &str = "cultures_subcultures_name_";
const DIFFICULTY_NAMES: &str = "random_localisation_strings_string_difficulty_level_";
const AUTOSAVE_NAMES: [&str; 2] = [
    "random_localisation_strings_string_auto_save_filename",
    "random_localisation_strings_string_auto_save_filename_legendary",
];
const DIFFICULTY_LEVELS: [&str; 5] = ["EASY", "NORMAL", "HARD", "VERY_HARD", "LEGENDARY"];
const FACTIONS_TABLE: &str = "db/factions_tables/";
const TEXT_TABLES: [&str; 4] = [
    "text/db/campaigns__",
    "text/db/regions__",
    "text/db/cultures_subcultures__",
    "text/db/random_localisation_strings__",
];
const FACTION_KEY_COLUMN: &str = "key";
const SUBCULTURE_COLUMN: &str = "subculture";

struct EsfReader<R> {
    inner: R,
}

struct EsfRecord {
    name_index: u16,
    version: u8,
    start: u64,
    children_start: u64,
    end: u64,
}

struct EsfExcerpt {
    head: Vec<u8>,
    tables_offset: u64,
    tables: Vec<u8>,
    names: Vec<String>,
}

struct SaveHeader {
    faction_key: String,
    faction: String,
    portrait_path: String,
    flag_path: String,
    turn: u32,
    season: String,
    campaign_id: String,
    is_ironman: bool,
    started_at: i64,
    saved_at: i64,
    save_name: String,
    campaign_key: String,
    game_version: String,
    region_keys: Vec<String>,
    mods: Vec<HistoryMod>,
    map: Option<PathBuf>,
}

struct HistoryMod {
    game_ref: String,
    steam_ref: Option<String>,
    turn: u32,
}

#[derive(Serialize)]
struct CampaignSave {
    campaign_id: String,
    campaign: String,
    faction_key: String,
    faction: String,
    race: Option<String>,
    turn: u32,
    season: String,
    is_ironman: bool,
    started_at: i64,
    regions: Vec<String>,
    mod_turns: HashMap<String, u32>,
    map: Option<PathBuf>,
    portrait: Option<PathBuf>,
    flag: Option<PathBuf>,
    flag_small: Option<PathBuf>,
}

#[derive(Serialize)]
struct CampaignSlowSave {
    difficulty: String,
}

#[derive(Default, Serialize, Deserialize)]
struct GameTexts {
    format: u32,
    game_version: String,
    schema_stamp: Option<u64>,
    campaigns: HashMap<String, String>,
    regions: HashMap<String, String>,
    races: HashMap<String, String>,
    difficulties: HashMap<String, String>,
    autosave_names: Vec<String>,
}

struct GameFiles {
    game: Arc<RpfmGameInfo>,
    pack: Pack,
    mod_packs: Vec<PathBuf>,
    mods: Option<Option<Pack>>,
}

struct FactionImages {
    portrait: Option<PathBuf>,
    flag: Option<PathBuf>,
    flag_small: Option<PathBuf>,
}

impl TotalWar {
    pub(super) fn read_save_batch(
        &self,
        reading: &SaveReading,
        saves: &[PathBuf],
    ) -> Vec<Result<SaveDetails, AppError>> {
        let headers: Vec<Result<SaveHeader, AppError>> = saves
            .par_iter()
            .map(|save| SaveHeader::read(save, reading.cache))
            .collect();
        let read: Vec<&SaveHeader> = headers.iter().flatten().collect();
        let game_version = self
            .installed_version(reading.install_path)
            .unwrap_or_default();
        let language = GameTexts::language(reading.install_path);
        let texts_file = reading.cache.join(format!("texts-{language}.json"));
        let schema_stamp = GameTexts::schema_stamp(reading.schema);
        let cached_texts = GameTexts::load(&texts_file)
            .filter(|texts| texts.is_current(&game_version, schema_stamp));
        let missing_factions: Vec<&SaveHeader> = read
            .iter()
            .copied()
            .filter(|header| !FactionImages::is_cached(reading, header, &game_version))
            .collect();
        let mut files = if cached_texts.is_none() || !missing_factions.is_empty() {
            match GameFiles::open(self.info.app_id, reading, &missing_factions) {
                Ok(files) => Some(files),
                Err(error) => {
                    tracing::warn!(%error, "game files not opened for saves");
                    None
                }
            }
        } else {
            None
        };
        let texts = match (cached_texts, files.as_mut()) {
            (Some(texts), _) => texts,
            (None, Some(files)) => {
                let texts = files.texts(&game_version, reading.schema, schema_stamp);
                if let Err(error) = texts.store(&texts_file) {
                    tracing::warn!(%error, "save texts not cached");
                }
                texts
            }
            (None, None) => GameTexts::default(),
        };
        if let Some(files) = files.as_mut() {
            let mut seen = HashSet::new();
            for header in missing_factions {
                if seen.insert(header.faction_key.as_str()) {
                    files.extract_faction_images(reading, header, &game_version);
                }
            }
        }
        headers
            .into_iter()
            .map(|header| header.and_then(|header| header.into_details(&texts, reading.cache)))
            .collect()
    }

    pub(super) fn read_slow_extra(
        &self,
        reading: &SaveReading,
        save: &Path,
    ) -> Result<serde_json::Value, AppError> {
        let difficulty = self.read_difficulty(reading, save)?;
        Ok(serde_json::to_value(CampaignSlowSave { difficulty })?)
    }

    fn read_difficulty(&self, reading: &SaveReading, save: &Path) -> Result<String, AppError> {
        let mut reader = EsfReader::open(save)?;
        let excerpt = EsfExcerpt::read(&mut reader)?;
        let root = excerpt.root(&mut reader)?;
        let mut env_source = None;
        for child in reader.children(&root)? {
            let name = excerpt.name(&child);
            if name == ENV_RECORD {
                env_source = Some(excerpt.env_prefix(&mut reader, &child)?);
                break;
            }
            if name == COMPRESSED_RECORD {
                let compressed = reader.bytes(child.start, child.end)?;
                let wrapper = record_bytes(root.name_index, root.version, &compressed);
                let wrapped = excerpt.decode(&[wrapper], &root)?;
                let unpacked = compressed_payload(wrapped.root_node())
                    .ok_or_else(|| unreadable("compressed campaign"))?
                    .as_slice()
                    .decompress()
                    .map_err(|error| AppError::Custom(error.to_string()))?;
                let mut inner = EsfReader {
                    inner: Cursor::new(unpacked),
                };
                let inner_excerpt = EsfExcerpt::read(&mut inner)?;
                let inner_root = inner_excerpt.root(&mut inner)?;
                for inner_child in inner.children(&inner_root)? {
                    if inner_excerpt.name(&inner_child) == ENV_RECORD {
                        let prefix = inner_excerpt.env_prefix(&mut inner, &inner_child)?;
                        let esf = inner_excerpt.decode(&[prefix], &inner_root)?;
                        return difficulty_of(&esf, &reading_texts(self, reading));
                    }
                }
                return Err(unreadable("campaign settings"));
            }
        }
        let prefix = env_source.ok_or_else(|| unreadable("campaign settings"))?;
        let esf = excerpt.decode(&[prefix], &root)?;
        difficulty_of(&esf, &reading_texts(self, reading))
    }
}

impl<R: Read + Seek> EsfReader<R> {
    fn u8(&mut self) -> Result<u8, AppError> {
        let mut bytes = [0; 1];
        self.inner.read_exact(&mut bytes)?;
        Ok(bytes[0])
    }

    fn u16(&mut self) -> Result<u16, AppError> {
        let mut bytes = [0; 2];
        self.inner.read_exact(&mut bytes)?;
        Ok(u16::from_le_bytes(bytes))
    }

    fn cauleb128(&mut self) -> Result<u32, AppError> {
        let mut value = 0u32;
        loop {
            let byte = self.u8()?;
            value = (value << 7) | u32::from(byte & 0x7f);
            if byte & 0x80 == 0 {
                return Ok(value);
            }
        }
    }

    fn position(&mut self) -> Result<u64, AppError> {
        Ok(self.inner.stream_position()?)
    }

    fn seek(&mut self, to: u64) -> Result<(), AppError> {
        self.inner.seek(SeekFrom::Start(to))?;
        Ok(())
    }

    fn bytes(&mut self, from: u64, to: u64) -> Result<Vec<u8>, AppError> {
        let size = to.checked_sub(from).ok_or_else(|| unreadable("file"))?;
        self.seek(from)?;
        let mut bytes = vec![0; size as usize];
        self.inner.read_exact(&mut bytes)?;
        Ok(bytes)
    }

    fn length(&mut self) -> Result<u64, AppError> {
        Ok(self.inner.seek(SeekFrom::End(0))?)
    }

    fn root(&mut self, tables_offset: u64) -> Result<EsfRecord, AppError> {
        self.seek(ESF_HEAD_BYTES)?;
        let root = self.record(true)?;
        if root.end > tables_offset {
            return Err(unreadable("file"));
        }
        Ok(root)
    }

    fn record(&mut self, is_root: bool) -> Result<EsfRecord, AppError> {
        let start = self.position()?;
        let flags = self.u8()?;
        if flags & IS_RECORD == 0 {
            return Err(unreadable("record"));
        }
        let (name_index, version) = if flags & HAS_NON_OPTIMIZED_INFO != 0 || is_root {
            let name_index = self.u16()?;
            (name_index, self.u8()?)
        } else {
            let low = self.u8()?;
            (
                (u16::from(flags & 1) << 8) + u16::from(low),
                (flags & 0x1e) >> 1,
            )
        };
        let size = self.cauleb128()?;
        let is_nested = flags & HAS_NESTED_BLOCKS != 0;
        let groups = if is_nested { self.cauleb128()? } else { 1 };
        let end = self.position()? + u64::from(size);
        if is_nested && groups > 0 {
            self.cauleb128()?;
        }
        Ok(EsfRecord {
            name_index,
            version,
            start,
            children_start: self.position()?,
            end,
        })
    }

    fn children(&mut self, parent: &EsfRecord) -> Result<Vec<EsfRecord>, AppError> {
        let mut children = Vec::new();
        let mut position = parent.children_start;
        while position < parent.end {
            self.seek(position)?;
            let child = self.record(false)?;
            if child.end > parent.end {
                return Err(unreadable("record"));
            }
            position = child.end;
            children.push(child);
        }
        Ok(children)
    }
}

impl EsfReader<BufReader<File>> {
    fn open(path: &Path) -> Result<Self, AppError> {
        Ok(Self {
            inner: BufReader::new(File::open(path)?),
        })
    }
}

impl EsfExcerpt {
    fn read<R: Read + Seek>(reader: &mut EsfReader<R>) -> Result<Self, AppError> {
        let head = reader.bytes(0, ESF_HEAD_BYTES)?;
        let tables_offset = u64::from(u32::from_le_bytes([head[12], head[13], head[14], head[15]]));
        let length = reader.length()?;
        if tables_offset < ESF_HEAD_BYTES || tables_offset > length {
            return Err(unreadable("file"));
        }
        let tables = reader.bytes(tables_offset, length)?;
        reader.seek(tables_offset)?;
        let count = reader.u16()?;
        let mut names = Vec::with_capacity(usize::from(count));
        for _ in 0..count {
            let size = reader.u16()?;
            let position = reader.position()?;
            let bytes = reader.bytes(position, position + u64::from(size))?;
            names.push(String::from_utf8_lossy(&bytes).into_owned());
        }
        Ok(Self {
            head,
            tables_offset,
            tables,
            names,
        })
    }

    fn root<R: Read + Seek>(&self, reader: &mut EsfReader<R>) -> Result<EsfRecord, AppError> {
        reader.root(self.tables_offset)
    }

    fn name(&self, record: &EsfRecord) -> &str {
        self.names
            .get(usize::from(record.name_index))
            .map(String::as_str)
            .unwrap_or_default()
    }

    fn env_prefix<R: Read + Seek>(
        &self,
        reader: &mut EsfReader<R>,
        env: &EsfRecord,
    ) -> Result<Vec<u8>, AppError> {
        reader.seek(env.children_start)?;
        loop {
            let at = reader.position()?;
            match reader.u8()? {
                BOOL => {
                    reader.u8()?;
                }
                BOOL_TRUE | BOOL_FALSE => {}
                ASCII => {
                    reader.bytes(at + 1, at + 5)?;
                    break;
                }
                marker if marker & IS_RECORD != 0 => {
                    reader.seek(at)?;
                    let skipped = reader.record(false)?;
                    reader.seek(skipped.end)?;
                }
                _ => return Err(unreadable("campaign settings")),
            }
        }
        let end = reader.position()?;
        let children = reader.bytes(env.children_start, end)?;
        Ok(record_bytes(env.name_index, env.version, &children))
    }

    fn decode(&self, parts: &[Vec<u8>], root: &EsfRecord) -> Result<ESF, AppError> {
        let body: Vec<u8> = parts.concat();
        let mut bytes = self.head.clone();
        bytes.extend(record_bytes(root.name_index, root.version, &body));
        let tables_offset = bytes.len() as u32;
        bytes[12..16].copy_from_slice(&tables_offset.to_le_bytes());
        bytes.extend_from_slice(&self.tables);
        ESF::decode(&mut Cursor::new(bytes), &None)
            .map_err(|error| AppError::Custom(error.to_string()))
    }
}

impl SaveHeader {
    fn read(path: &Path, cache: &Path) -> Result<Self, AppError> {
        let mut reader = EsfReader::open(path)?;
        let excerpt = EsfExcerpt::read(&mut reader)?;
        let root = excerpt.root(&mut reader)?;
        let mut parts = Vec::new();
        for child in reader.children(&root)? {
            if HEADER_RECORDS.contains(&excerpt.name(&child)) {
                parts.push(reader.bytes(child.start, child.end)?);
            }
        }
        let esf = excerpt.decode(&parts, &root)?;
        let header = top_record(&esf, HEADER_RECORD).ok_or_else(|| unreadable("save header"))?;
        let mut header = Self::parse(header)?;
        header.map = match SaveHeader::write_map(&esf, path, cache) {
            Ok(map) => map,
            Err(error) => {
                tracing::warn!(save = %path.display(), %error, "save map not written");
                None
            }
        };
        Ok(header)
    }

    fn parse(header: &RecordNode) -> Result<Self, AppError> {
        let nodes = header
            .children()
            .first()
            .ok_or_else(|| unreadable("save header"))?;
        let texts: Vec<&str> = nodes
            .iter()
            .filter_map(|node| match node {
                NodeType::Ascii(text) | NodeType::Utf16(text) => Some(text.as_str()),
                _ => None,
            })
            .collect();
        let [
            faction_key,
            portrait_path,
            season,
            flag_path,
            faction,
            save_name,
            campaign_key,
            _,
            game_version,
            ..,
        ] = texts.as_slice()
        else {
            return Err(unreadable("save header"));
        };
        let turn = nodes
            .iter()
            .find_map(|node| match node {
                NodeType::U32(value) => Some(*value.value()),
                _ => None,
            })
            .ok_or_else(|| unreadable("turn"))?;
        let mode = nodes
            .iter()
            .find_map(|node| match node {
                NodeType::Unknown25(value) => Some(*value),
                _ => None,
            })
            .unwrap_or_default();
        let session =
            child_record(nodes, SESSION_RECORD).ok_or_else(|| unreadable("campaign id"))?;
        let session_nodes = session
            .children()
            .first()
            .ok_or_else(|| unreadable("campaign id"))?;
        let campaign_id = session_nodes
            .iter()
            .find_map(|node| match node {
                NodeType::Utf16(text) => Some(text.clone()),
                _ => None,
            })
            .ok_or_else(|| unreadable("campaign id"))?;
        let started_at = child_record(session_nodes, TIMESTAMP_RECORD)
            .map(timestamp_of)
            .unwrap_or_default();
        let saved_at = child_record(nodes, TIMESTAMP_RECORD)
            .map(timestamp_of)
            .unwrap_or_default();
        let region_keys = nodes
            .iter()
            .find_map(|node| match node {
                NodeType::AsciiArray(keys) => Some(keys.clone()),
                _ => None,
            })
            .unwrap_or_default();
        let mods = child_record(nodes, MOD_HISTORY_RECORD)
            .map(mods_of)
            .unwrap_or_default();
        Ok(Self {
            faction_key: faction_key.to_string(),
            faction: faction.to_string(),
            portrait_path: portrait_path.to_string(),
            flag_path: flag_path.to_string(),
            turn,
            season: season.to_string(),
            campaign_id,
            is_ironman: mode == IRONMAN_MODE,
            started_at,
            saved_at,
            save_name: save_name.to_string(),
            campaign_key: campaign_key.to_string(),
            game_version: version_number(game_version),
            region_keys,
            mods,
            map: None,
        })
    }

    fn write_map(esf: &ESF, save: &Path, cache: &Path) -> Result<Option<PathBuf>, AppError> {
        let Some(header) = top_record(esf, HEADER_RECORD) else {
            return Ok(None);
        };
        let Some(nodes) = header.children().first() else {
            return Ok(None);
        };
        let Some(maps) = child_record(nodes, MAPS_RECORD) else {
            return Ok(None);
        };
        let Some(map_nodes) = maps.children().first() else {
            return Ok(None);
        };
        let mut sizes = map_nodes.iter().filter_map(|node| match node {
            NodeType::U32(value) => Some(*value.value()),
            _ => None,
        });
        let (Some(width), Some(height)) = (sizes.next(), sizes.next()) else {
            return Ok(None);
        };
        let Some(pixels) = map_nodes.iter().find_map(|node| match node {
            NodeType::U32Array(pixels) => Some(pixels.value()),
            _ => None,
        }) else {
            return Ok(None);
        };
        if pixels.len() as u64 != u64::from(width) * u64::from(height) {
            return Ok(None);
        }
        let rgb: Vec<u8> = pixels
            .iter()
            .flat_map(|pixel| {
                let [red, green, blue, _] = pixel.to_le_bytes();
                [red, green, blue]
            })
            .collect();
        let folder = cache.join(MAPS_FOLDER);
        fs::create_dir_all(&folder)?;
        let mut hasher = DefaultHasher::new();
        file_name_string(save).hash(&mut hasher);
        let file = folder.join(format!("{:016x}.jpg", hasher.finish()));
        JpegEncoder::new_with_quality(BufWriter::new(File::create(&file)?), MAP_QUALITY)
            .write_image(&rgb, width, height, ExtendedColorType::Rgb8)?;
        Ok(Some(file))
    }

    fn into_details(self, texts: &GameTexts, cache: &Path) -> Result<SaveDetails, AppError> {
        let images = FactionImages::cached(cache, &self.faction_key);
        let is_autosave = self.is_ironman
            || texts
                .autosave_names
                .iter()
                .any(|name| !name.is_empty() && self.save_name.contains(name.as_str()));
        let save_name = display_name(&self.save_name, &self.faction);
        let first_turn = self
            .mods
            .iter()
            .map(|history| history.turn)
            .min()
            .unwrap_or_default();
        let mods = self
            .mods
            .iter()
            .rev()
            .map(|history| SaveMod {
                game_ref: history.game_ref.clone(),
                steam_ref: history.steam_ref.clone(),
                is_order_known: history.turn <= first_turn,
            })
            .collect();
        let mod_turns = self
            .mods
            .into_iter()
            .map(|history| (history.game_ref, history.turn))
            .collect();
        let campaign = CampaignSave {
            campaign: texts
                .campaigns
                .get(&self.campaign_key)
                .cloned()
                .unwrap_or(self.campaign_key),
            race: texts.races.get(&self.faction_key).cloned(),
            regions: self
                .region_keys
                .iter()
                .map(|key| {
                    texts
                        .regions
                        .get(key)
                        .cloned()
                        .unwrap_or_else(|| key.clone())
                })
                .collect(),
            campaign_id: self.campaign_id,
            faction_key: self.faction_key,
            faction: self.faction,
            turn: self.turn,
            season: self.season,
            is_ironman: self.is_ironman,
            started_at: self.started_at,
            mod_turns,
            map: self.map,
            portrait: images.portrait,
            flag: images.flag,
            flag_small: images.flag_small,
        };
        Ok(SaveDetails {
            save_name,
            saved_at: self.saved_at,
            is_autosave,
            game_version: self.game_version,
            mods,
            extra: serde_json::to_value(campaign)?,
        })
    }
}

impl GameTexts {
    fn language(install_path: &Path) -> String {
        fs::read_to_string(install_path.join(LANGUAGE_FILE))
            .map(|code| code.trim().to_lowercase())
            .ok()
            .filter(|code| !code.is_empty())
            .unwrap_or_else(|| DEFAULT_LANGUAGE.to_owned())
    }

    fn load(file: &Path) -> Option<Self> {
        let texts: Self = serde_json::from_slice(&fs::read(file).ok()?).ok()?;
        (texts.format == TEXTS_FORMAT).then_some(texts)
    }

    fn store(&self, file: &Path) -> Result<(), AppError> {
        if let Some(folder) = file.parent() {
            fs::create_dir_all(folder)?;
        }
        let staging = file.with_extension(STAGING_EXTENSION);
        fs::write(&staging, serde_json::to_vec(self)?)?;
        fs::rename(staging, file)?;
        Ok(())
    }

    fn is_current(&self, game_version: &str, schema_stamp: Option<u64>) -> bool {
        self.game_version == game_version && self.schema_stamp == schema_stamp
    }

    fn schema_stamp(schema: Option<&Path>) -> Option<u64> {
        fs::metadata(schema?)
            .and_then(|metadata| metadata.modified())
            .ok()
            .and_then(|modified| modified.duration_since(UNIX_EPOCH).ok())
            .map(|elapsed| elapsed.as_secs())
    }
}

impl GameFiles {
    fn open(app_id: u32, reading: &SaveReading, headers: &[&SaveHeader]) -> Result<Self, AppError> {
        let game = rpfm_game(app_id)?;
        let packs = game
            .ca_packs_paths(reading.install_path)
            .map_err(|error| AppError::Custom(error.to_string()))?;
        let mut mod_packs = Vec::new();
        let mut seen = HashSet::new();
        for header in headers {
            for save_mod in &header.mods {
                if let Some(folder) = reading.mod_folders.get(&save_mod.game_ref) {
                    if seen.insert(&save_mod.game_ref) {
                        mod_packs.push(folder.join(&save_mod.game_ref));
                    }
                }
            }
        }
        let pack = Pack::read_and_merge(&packs, &game, true, false, false)
            .map_err(|error| AppError::Custom(error.to_string()))?;
        Ok(Self {
            game,
            pack,
            mod_packs,
            mods: None,
        })
    }

    fn texts(
        &mut self,
        game_version: &str,
        schema: Option<&Path>,
        schema_stamp: Option<u64>,
    ) -> GameTexts {
        let mut extra = DecodeableExtraData::default();
        extra.set_game_info(Some(self.game.as_ref()));
        let schema = schema.and_then(load_schema);
        extra.set_schema(schema.as_deref());
        let extra = Some(extra);
        let mut texts = GameTexts {
            format: TEXTS_FORMAT,
            game_version: game_version.to_owned(),
            schema_stamp,
            autosave_names: vec![String::new(); AUTOSAVE_NAMES.len()],
            ..GameTexts::default()
        };
        let mut race_names = HashMap::new();
        let mut subcultures = HashMap::new();
        for file in self.pack.files_by_type_mut(&[FileType::Loc, FileType::DB]) {
            let path = file.path_in_container_raw().to_lowercase();
            let is_wanted = match file.file_type() {
                FileType::DB => path.starts_with(FACTIONS_TABLE),
                _ => TEXT_TABLES.iter().any(|table| path.starts_with(table)),
            };
            if !is_wanted {
                continue;
            }
            match file.decode(&extra, false, true) {
                Ok(Some(RFileDecoded::Loc(loc))) => {
                    for row in loc.data().iter() {
                        let (Some(key), Some(text)) = (row.first(), row.get(1)) else {
                            continue;
                        };
                        texts.take_loc(
                            &key.data_to_string(),
                            &text.data_to_string(),
                            &mut race_names,
                        );
                    }
                }
                Ok(Some(RFileDecoded::DB(db))) => {
                    let fields = db.definition().fields_processed();
                    let column = |name: &str| fields.iter().position(|field| field.name() == name);
                    let (Some(key_column), Some(subculture_column)) =
                        (column(FACTION_KEY_COLUMN), column(SUBCULTURE_COLUMN))
                    else {
                        continue;
                    };
                    for row in db.data().iter() {
                        if let (Some(key), Some(subculture)) =
                            (row.get(key_column), row.get(subculture_column))
                        {
                            subcultures.insert(
                                key.data_to_string().into_owned(),
                                subculture.data_to_string().into_owned(),
                            );
                        }
                    }
                }
                _ => {}
            }
        }
        texts.races = subcultures
            .into_iter()
            .filter_map(|(faction, subculture)| {
                race_names
                    .get(&subculture)
                    .map(|race| (faction, race.clone()))
            })
            .collect();
        texts
    }

    fn extract_faction_images(
        &mut self,
        reading: &SaveReading,
        header: &SaveHeader,
        game_version: &str,
    ) {
        let folder = FactionImages::folder(reading.cache, &header.faction_key);
        let flag_folder = header.flag_path.replace('\\', "/");
        let sources = [
            (header.portrait_path.replace('\\', "/"), PORTRAIT_FILE),
            (format!("{flag_folder}/{FLAG_SOURCE}"), FLAG_FILE),
            (
                format!("{flag_folder}/{FLAG_SMALL_SOURCE}"),
                FLAG_SMALL_FILE,
            ),
        ];
        let mut found = Vec::new();
        for (source, target) in sources {
            if let Some(bytes) = self.image(&source) {
                found.push((target, bytes));
            }
        }
        let is_portrait_found = found.iter().any(|(target, _)| *target == PORTRAIT_FILE);
        let written = fs::create_dir_all(&folder).and_then(|()| {
            for (target, bytes) in found {
                fs::write(folder.join(target), bytes)?;
            }
            if !is_portrait_found {
                fs::write(
                    folder.join(NOT_FOUND_MARKER),
                    FactionImages::stamp(reading, header, game_version),
                )?;
            }
            Ok(())
        });
        if let Err(error) = written {
            tracing::warn!(%error, faction = %header.faction_key, "faction images not cached");
        }
    }

    fn image(&mut self, source: &str) -> Option<Vec<u8>> {
        if let Some(bytes) = Self::file_bytes(&mut self.pack, source) {
            return Some(bytes);
        }
        if self.mods.is_none() && !self.mod_packs.is_empty() {
            self.mods = Some(
                Pack::read_and_merge(&self.mod_packs, &self.game, true, false, false)
                    .inspect_err(|error| tracing::warn!(%error, "mod packs not opened for saves"))
                    .ok(),
            );
        }
        Self::file_bytes(self.mods.as_mut()?.as_mut()?, source)
    }

    fn file_bytes(pack: &mut Pack, source: &str) -> Option<Vec<u8>> {
        let file = pack.file_mut(source, true)?;
        file.load()
            .and_then(|()| file.cached().map(<[u8]>::to_vec))
            .inspect_err(|error| tracing::warn!(%error, %source, "faction image not read"))
            .ok()
    }
}

impl GameTexts {
    fn take_loc(&mut self, key: &str, text: &str, race_names: &mut HashMap<String, String>) {
        if let Some(campaign) = key.strip_prefix(CAMPAIGN_NAMES) {
            self.campaigns.insert(campaign.to_owned(), text.to_owned());
        } else if let Some(region) = key.strip_prefix(REGION_NAMES) {
            self.regions.insert(region.to_owned(), text.to_owned());
        } else if let Some(subculture) = key.strip_prefix(RACE_NAMES) {
            race_names.insert(subculture.to_owned(), text.to_owned());
        } else if let Some(level) = key.strip_prefix(DIFFICULTY_NAMES) {
            if let Some(difficulty) = level
                .parse::<usize>()
                .ok()
                .and_then(|level| level.checked_sub(1))
                .and_then(|index| DIFFICULTY_LEVELS.get(index))
            {
                self.difficulties
                    .insert((*difficulty).to_owned(), text.to_owned());
            }
        } else if let Some(index) = AUTOSAVE_NAMES.iter().position(|name| *name == key) {
            self.autosave_names[index] = text.to_owned();
        }
    }
}

impl FactionImages {
    fn folder(cache: &Path, faction_key: &str) -> PathBuf {
        cache.join(FACTIONS_FOLDER).join(faction_key)
    }

    fn is_cached(reading: &SaveReading, header: &SaveHeader, game_version: &str) -> bool {
        let folder = Self::folder(reading.cache, &header.faction_key);
        folder.join(PORTRAIT_FILE).is_file()
            || fs::read_to_string(folder.join(NOT_FOUND_MARKER))
                .is_ok_and(|stamp| stamp == Self::stamp(reading, header, game_version))
    }

    fn stamp(reading: &SaveReading, header: &SaveHeader, game_version: &str) -> String {
        let mut lines = vec![game_version];
        lines.extend(
            header
                .mods
                .iter()
                .map(|save_mod| save_mod.game_ref.as_str())
                .filter(|game_ref| reading.mod_folders.contains_key(*game_ref)),
        );
        lines.join("\n")
    }

    fn cached(cache: &Path, faction_key: &str) -> Self {
        let folder = Self::folder(cache, faction_key);
        let existing = |name: &str| Some(folder.join(name)).filter(|file| file.is_file());
        Self {
            portrait: existing(PORTRAIT_FILE),
            flag: existing(FLAG_FILE),
            flag_small: existing(FLAG_SMALL_FILE),
        }
    }
}

fn reading_texts(game: &TotalWar, reading: &SaveReading) -> GameTexts {
    let language = GameTexts::language(reading.install_path);
    let version = game
        .installed_version(reading.install_path)
        .unwrap_or_default();
    GameTexts::load(&reading.cache.join(format!("texts-{language}.json")))
        .filter(|texts| texts.game_version == version)
        .unwrap_or_default()
}

fn difficulty_of(esf: &ESF, texts: &GameTexts) -> Result<String, AppError> {
    let env = top_record(esf, ENV_RECORD).ok_or_else(|| unreadable("campaign settings"))?;
    let key = env
        .children()
        .first()
        .and_then(|nodes| {
            nodes.iter().rev().find_map(|node| match node {
                NodeType::Ascii(text) => Some(text.clone()),
                _ => None,
            })
        })
        .ok_or_else(|| unreadable("difficulty"))?;
    Ok(texts.difficulties.get(&key).cloned().unwrap_or(key))
}

fn top_record<'a>(esf: &'a ESF, name: &str) -> Option<&'a RecordNode> {
    let NodeType::Record(root) = esf.root_node() else {
        return None;
    };
    root.children()
        .iter()
        .flatten()
        .find_map(|node| match node {
            NodeType::Record(record) if record.name() == name => Some(record.as_ref()),
            _ => None,
        })
}

fn child_record<'a>(nodes: &'a [NodeType], name: &str) -> Option<&'a RecordNode> {
    nodes.iter().find_map(|node| match node {
        NodeType::Record(record) if record.name() == name => Some(record.as_ref()),
        _ => None,
    })
}

fn timestamp_of(record: &RecordNode) -> i64 {
    let values: Vec<i64> = record
        .children()
        .iter()
        .flatten()
        .filter_map(|node| match node {
            NodeType::U32(value) => Some(i64::from(*value.value())),
            _ => None,
        })
        .collect();
    let [year, month, day, _, _, hour, minute, second, ..] = values.as_slice() else {
        return 0;
    };
    unix_from_utc(*year, *month, *day, *hour, *minute, *second)
}

fn mods_of(history: &RecordNode) -> Vec<HistoryMod> {
    history
        .children()
        .iter()
        .filter_map(|entry| {
            let mut texts = entry.iter().filter_map(|node| match node {
                NodeType::Ascii(text) => Some(text.as_str()),
                _ => None,
            });
            let (game_ref, source_ref) = (texts.next()?, texts.next()?);
            if source_ref == CAMPAIGN_PACK_REF {
                return None;
            }
            let turn = entry.iter().find_map(|node| match node {
                NodeType::U32(value) => Some(*value.value()),
                _ => None,
            })?;
            Some(HistoryMod {
                game_ref: game_ref.to_owned(),
                steam_ref: source_ref
                    .chars()
                    .all(|character| character.is_ascii_digit())
                    .then(|| source_ref.to_owned()),
                turn,
            })
        })
        .collect()
}

fn compressed_payload(node: &NodeType) -> Option<Vec<u8>> {
    let NodeType::Record(record) = node else {
        return None;
    };
    if record.name() == COMPRESSED_RECORD {
        let nodes = record.children().first()?;
        let NodeType::U8Array(data) = nodes.first()? else {
            return None;
        };
        let info = nodes.iter().find_map(|node| match node {
            NodeType::Record(info) => info.children().first(),
            _ => None,
        })?;
        let length = info.iter().find_map(|node| match node {
            NodeType::U32(value) => Some(*value.value()),
            _ => None,
        })?;
        let magic = info.iter().find_map(|node| match node {
            NodeType::U8Array(magic) => Some(magic),
            _ => None,
        })?;
        let mut payload = length.to_le_bytes().to_vec();
        payload.extend_from_slice(magic);
        payload.extend_from_slice(data);
        return Some(payload);
    }
    record
        .children()
        .iter()
        .flatten()
        .find_map(compressed_payload)
}

fn record_bytes(name_index: u16, version: u8, body: &[u8]) -> Vec<u8> {
    let mut bytes = vec![IS_RECORD | HAS_NON_OPTIMIZED_INFO];
    bytes.extend_from_slice(&name_index.to_le_bytes());
    bytes.push(version);
    bytes.extend(cauleb128(body.len() as u32));
    bytes.extend_from_slice(body);
    bytes
}

fn cauleb128(mut value: u32) -> Vec<u8> {
    let mut bytes = vec![(value & 0x7f) as u8];
    value >>= 7;
    while value != 0 {
        bytes.push((value & 0x7f) as u8 | 0x80);
        value >>= 7;
    }
    bytes.reverse();
    bytes
}

fn display_name(save_name: &str, faction: &str) -> String {
    let name = save_name
        .strip_prefix(&format!("{faction}_"))
        .unwrap_or(save_name);
    name.split(&format!(".{faction}."))
        .next()
        .unwrap_or(name)
        .to_owned()
}

fn version_number(version: &str) -> String {
    version
        .trim_start_matches('v')
        .split_whitespace()
        .next()
        .unwrap_or_default()
        .to_owned()
}

fn unreadable(part: &str) -> AppError {
    AppError::Custom(format!("The save's {part} couldn't be read."))
}
